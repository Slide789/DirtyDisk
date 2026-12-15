//! Turns the raw answers of one drive into a [`DriveReport`].

use crate::assess::{assess, temperature_limit, AssessInput};
use crate::ata::devstats::{parse_device_stats, DeviceStats};
use crate::ata::identify::{parse_identify, sata_gen_gbps, AtaIdentify};
use crate::ata::selftest::{
    parse_ext_self_test_log, parse_self_test_log as parse_ata_log, status_key,
};
use crate::ata::smart::{decode_self_test_exec, parse_smart_data, AtaSelfTestExec, SmartData};
use crate::attrdb::{attr_key, lifetime_attribute, raw_kind, RawKind, CAUTION_COUNTERS};
use crate::bytes::to_hex;
use crate::model::*;
use crate::nvme::health::{parse_health_log, NvmeHealth, CW_TEMPERATURE};
use crate::nvme::identify::{parse_identify_controller, NvmeIdentify};
use crate::nvme::selftest::{parse_self_test_log as parse_nvme_log, result_key};
use crate::vendor::{self, host_write_unit, unit_bytes, Vendor};
use crate::winstructs::{parse_device_descriptor, parse_temperature_descriptor, Bus};

fn sat(v: u128) -> u64 {
    u64::try_from(v).unwrap_or(u64::MAX)
}

struct Parsed {
    ata_id: Option<AtaIdentify>,
    ata_smart: Option<SmartData>,
    devstats: DeviceStats,
    nvme_id: Option<NvmeIdentify>,
    nvme_health: Option<NvmeHealth>,
}

fn parse(raw: &RawDrive) -> Parsed {
    let mut p = Parsed {
        ata_id: None,
        ata_smart: None,
        devstats: DeviceStats::default(),
        nvme_id: None,
        nvme_health: None,
    };
    if let Some(a) = &raw.ata {
        p.ata_id = a.identify.as_deref().and_then(|b| parse_identify(b).ok());
        p.ata_smart = a
            .smart_data
            .as_deref()
            .and_then(|d| parse_smart_data(d, a.smart_thresholds.as_deref()).ok());
        p.devstats = parse_device_stats(&a.devstats);
    }
    if let Some(n) = &raw.nvme {
        p.nvme_id = n
            .identify
            .as_deref()
            .and_then(|b| parse_identify_controller(b).ok());
        p.nvme_health = n.health.as_deref().and_then(|b| parse_health_log(b).ok());
    }
    p
}

/// Analyses one drive.
pub fn analyze(raw: &RawDrive) -> DriveReport {
    let p = parse(raw);
    let desc = raw
        .descriptor
        .as_deref()
        .and_then(parse_device_descriptor)
        .unwrap_or_default();
    let mut bus = Bus::from_storage_bus_type(desc.bus_type);
    if raw.descriptor.is_none() && p.nvme_id.is_some() {
        bus = Bus::Nvme;
    }

    // Identity: device answers beat the Windows descriptor.
    let (model, serial, firmware) = if let Some(n) = &p.nvme_id {
        (n.model.clone(), n.serial.clone(), n.firmware.clone())
    } else if let Some(a) = &p.ata_id {
        (a.model.clone(), a.serial.clone(), a.firmware.clone())
    } else {
        let model = [desc.vendor.as_str(), desc.product.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        (model, desc.serial.clone(), desc.revision.clone())
    };
    let model = if model.is_empty() {
        format!("Disk {}", raw.disk_number)
    } else {
        model
    };

    let vendor = match &p.nvme_id {
        Some(n) => match vendor::from_pci_vendor(n.pci_vendor_id) {
            Vendor::Other => vendor::from_model(&model),
            v => v,
        },
        None => vendor::from_model(&model),
    };

    let media = if p.nvme_id.is_some() || p.nvme_health.is_some() {
        Media::Ssd
    } else if let Some(a) = p.ata_id.as_ref().filter(|a| a.rotation_rpm.is_some()) {
        if a.non_rotating {
            Media::Ssd
        } else {
            Media::Hdd
        }
    } else {
        match raw.seek_penalty {
            Some(true) => Media::Hdd,
            Some(false) => Media::Ssd,
            None => Media::Unknown,
        }
    };

    let logical = p.ata_id.as_ref().map(|a| a.logical_sector_size);
    let capacity_bytes = raw
        .size_bytes
        .filter(|&s| s > 0)
        .or_else(|| {
            p.ata_id
                .as_ref()
                .filter(|a| a.sectors > 0)
                .map(|a| a.sectors * u64::from(a.logical_sector_size))
        })
        .or_else(|| {
            p.nvme_id
                .as_ref()
                .filter(|n| n.total_capacity > 0)
                .map(|n| sat(n.total_capacity))
        });

    let interface = if bus == Bus::Usb {
        Some(Interface::Usb)
    } else if let Some(l) = raw.pcie.filter(|_| p.nvme_id.is_some() || bus == Bus::Nvme) {
        Some(Interface::Pcie {
            gen: l.gen,
            width: l.width,
        })
    } else {
        p.ata_id
            .as_ref()
            .filter(|a| a.sata_gen_max.is_some())
            .map(|a| Interface::Sata {
                current_gbps: a.sata_gen_current.map(sata_gen_gbps),
                max_gbps: a.sata_gen_max.map(sata_gen_gbps),
            })
    };

    let mut features = Vec::new();
    let mut standards = Vec::new();
    if let Some(a) = &p.ata_id {
        let flags = [
            (a.smart_supported, "smart"),
            (a.trim, "trim"),
            (a.ncq, "ncq"),
            (a.lba48, "lba48"),
            (a.apm, "apm"),
            (a.devslp, "devslp"),
            (a.security, "security"),
            (a.write_cache, "writeCache"),
            (a.self_test_supported, "selfTest"),
            (a.gpl_supported, "gpl"),
        ];
        features.extend(flags.iter().filter(|f| f.0).map(|f| f.1.to_string()));
        standards.extend(a.ata_version.clone());
        standards.extend(a.sata_version.clone());
    }
    if let Some(n) = &p.nvme_id {
        features.push("smart".into());
        let flags = [
            (n.dataset_management, "trim"),
            (n.apst, "apst"),
            (n.volatile_write_cache, "writeCache"),
            (n.self_test_supported, "selfTest"),
        ];
        features.extend(flags.iter().filter(|f| f.0).map(|f| f.1.to_string()));
        if let Some(v) = &n.version {
            standards.push(format!("NVMe {v}"));
        }
    }

    let ata_status = raw.ata.as_ref().and_then(|a| a.smart_status);
    let protocol = if p.nvme_health.is_some() || p.nvme_id.is_some() {
        Some("nvme".to_string())
    } else if p.ata_id.is_some() || p.ata_smart.is_some() {
        Some("ata".to_string())
    } else {
        None
    };
    let transport = match protocol.as_deref() {
        Some("nvme") => raw.nvme.as_ref().map(|n| n.transport.clone()),
        Some("ata") => raw.ata.as_ref().map(|a| a.transport.clone()),
        _ => raw.wmi.as_ref().map(|_| "wmi".to_string()),
    };

    // Temperature: device data first, then Windows' own property, then WMI.
    let desc_temp = raw
        .temperature
        .as_deref()
        .and_then(parse_temperature_descriptor)
        .and_then(|t| t.sensors.first().copied())
        .map(i32::from);
    let ata_temp = p.ata_smart.as_ref().and_then(|s| {
        [194u8, 190]
            .iter()
            .filter_map(|id| s.attribute(*id))
            .map(|a| i32::from(a.raw[0]))
            .find(|&t| t > 0 && t < 128)
    });
    let temperature_c = p
        .nvme_health
        .as_ref()
        .and_then(|h| h.temperature_c())
        .or(ata_temp)
        .or(p.devstats.current_temperature.map(i32::from))
        .or(desc_temp)
        .or(raw
            .wmi
            .as_ref()
            .and_then(|w| w.temperature)
            .filter(|&t| t > 0)
            .map(|t| t as i32));
    let temperature_max_c = p.devstats.highest_temperature.map(i32::from).or(raw
        .wmi
        .as_ref()
        .and_then(|w| w.temperature_max)
        .filter(|&t| t > 0)
        .map(|t| t as i32));

    let summary = build_summary(
        &p,
        raw,
        vendor,
        media,
        logical,
        temperature_c,
        temperature_max_c,
    );

    let unavailable = unavailable_reason(raw, &p, bus);
    let smart = match unavailable {
        Some(r) => SmartState::Unavailable { reason: r.into() },
        None => build_rows(&p, raw, vendor, media),
    };

    let assessment = assess(&AssessInput {
        media,
        vendor,
        ata_smart: p.ata_smart.as_ref(),
        ata_status,
        nvme: p.nvme_health.as_ref(),
        wmi: raw.wmi.as_ref(),
        summary: &summary,
        unavailable,
    });

    let self_test = build_self_test(&p, raw);

    let identity = identity_key(&model, &serial, capacity_bytes);

    DriveReport {
        id: format!("disk{}", raw.disk_number),
        disk_number: raw.disk_number,
        identity,
        model,
        serial,
        firmware,
        vendor: vendor.display().map(str::to_string),
        capacity_bytes,
        bus,
        media,
        rpm: p
            .ata_id
            .as_ref()
            .and_then(|a| a.rotation_rpm)
            .filter(|&r| r > 1),
        form_factor: p.ata_id.as_ref().and_then(|a| a.form_factor.clone()),
        interface,
        letters: raw.letters.clone(),
        features,
        standards,
        logical_sector_size: logical,
        physical_sector_size: p.ata_id.as_ref().map(|a| a.physical_sector_size),
        protocol,
        transport,
        smart,
        summary,
        assessment,
        trends: Vec::new(),
        forecast: None,
        self_test,
    }
}

/// Key that identifies a physical drive across scans and disk renumbering.
pub fn identity_key(model: &str, serial: &str, capacity: Option<u64>) -> String {
    let clean = |s: &str| {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
            .collect::<String>()
            .trim()
            .to_string()
    };
    if serial.trim().is_empty() {
        format!("{}|cap{}", clean(model), capacity.unwrap_or(0))
    } else {
        format!("{}|{}", clean(model), clean(serial))
    }
}

/// True if the drive answered SMART RETURN STATUS but aborted SMART READ
/// DATA. Some hard drives (seen on a WD5000AAKX) do that while their
/// self-test runs.
fn ata_busy(raw: &RawDrive) -> bool {
    raw.ata
        .as_ref()
        .is_some_and(|a| a.smart_data.is_none() && a.smart_status.is_some())
        && raw.notes.iter().any(|n| {
            n.contains(":smart_data:ata_error=") || n.contains(":smart_data:driver_error=")
        })
}

fn unavailable_reason(raw: &RawDrive, p: &Parsed, bus: Bus) -> Option<&'static str> {
    if p.nvme_health.is_some() || p.ata_smart.is_some() || raw.wmi.is_some() {
        return None;
    }
    if ata_busy(raw) {
        return Some("busy");
    }
    let denied = raw.notes.iter().any(|n| n.contains("access_denied"));
    Some(match bus {
        Bus::Raid => "raid",
        Bus::Virtual | Bus::Spaces => "virtual",
        _ if denied => "accessDenied",
        _ if p
            .ata_id
            .as_ref()
            .is_some_and(|a| a.smart_supported && !a.smart_enabled) =>
        {
            "smartDisabled"
        }
        _ if p.ata_id.as_ref().is_some_and(|a| !a.smart_supported) => "notSupported",
        Bus::Usb => "usbNoPassthrough",
        Bus::Sd | Bus::Mmc => "notSupported",
        _ => "noData",
    })
}

#[allow(clippy::too_many_arguments)]
fn build_summary(
    p: &Parsed,
    raw: &RawDrive,
    vendor: Vendor,
    media: Media,
    logical: Option<u32>,
    temperature_c: Option<i32>,
    temperature_max_c: Option<i32>,
) -> Summary {
    let mut s = Summary {
        temperature_c,
        temperature_max_c,
        temperature_limit_c: temperature_limit(media),
        ..Default::default()
    };
    if let Some(h) = &p.nvme_health {
        s.power_on_hours = Some(sat(h.power_on_hours));
        s.power_cycles = Some(sat(h.power_cycles));
        s.unsafe_shutdowns = Some(sat(h.unsafe_shutdowns));
        s.bytes_written = Some(sat(h.bytes_written()));
        s.bytes_read = Some(sat(h.bytes_read()));
        s.wear_used = Some(u32::from(h.percentage_used));
        s.wear_source = Some("nvme".into());
        s.media_errors = Some(sat(h.media_errors));
    }
    let ds = &p.devstats;
    if let Some(sm) = &p.ata_smart {
        let a = |id: u8| sm.attribute(id);
        s.power_on_hours = a(9).map(|x| x.raw32()).or(ds.power_on_hours);
        s.power_cycles = a(12).map(|x| x.raw32()).or(ds.power_on_resets);
        let unsafe_id = if media == Media::Ssd {
            [174u8, 192]
        } else {
            [192, 174]
        };
        s.unsafe_shutdowns = unsafe_id.iter().find_map(|&id| a(id)).map(|x| x.raw32());
        s.reallocated = a(5).map(|x| x.raw32()).or(ds.reallocated_sectors);
        s.pending = a(197).map(|x| x.raw32());

        let sector = u64::from(logical.unwrap_or(512));
        let ssd = media == Media::Ssd;
        let unit = host_write_unit(vendor, ssd);
        if let Some(w) = ds.logical_sectors_written {
            s.bytes_written = Some(w.saturating_mul(sector));
        } else if let Some(attr) = a(241) {
            match unit {
                Some(u) => {
                    s.bytes_written = Some(
                        attr.raw48()
                            .saturating_mul(unit_bytes(u, logical.unwrap_or(512))),
                    )
                }
                None => s.host_writes_raw = Some(attr.raw48()),
            }
        }
        if let Some(r) = ds.logical_sectors_read {
            s.bytes_read = Some(r.saturating_mul(sector));
        } else if let (Some(attr), Some(u)) = (a(242), unit) {
            s.bytes_read = Some(
                attr.raw48()
                    .saturating_mul(unit_bytes(u, logical.unwrap_or(512))),
            );
        }

        if ssd {
            if let Some(pu) = ds.percentage_used {
                s.wear_used = Some(u32::from(pu));
                s.wear_source = Some("devstats".into());
            } else if let Some((id, cur)) = lifetime_attribute(vendor)
                .iter()
                .filter_map(|&id| a(id).map(|x| (id, x.current)))
                .find(|(_, cur)| (1..=100).contains(cur))
            {
                s.wear_used = Some(100 - u32::from(cur));
                s.wear_source = Some(format!("attr{id}"));
            }
        }
    } else if p.ata_id.is_some() {
        s.power_on_hours = ds.power_on_hours;
        s.power_cycles = ds.power_on_resets;
    }
    if let Some(w) = &raw.wmi {
        s.power_on_hours = s.power_on_hours.or(w.power_on_hours.map(u64::from));
        s.power_cycles = s.power_cycles.or(w.start_stop_cycles.map(u64::from));
        if media == Media::Ssd && s.wear_used.is_none() {
            if let Some(wear) = w.wear {
                s.wear_used = Some(u32::from(wear));
                s.wear_source = Some("wmi".into());
            }
        }
    }
    if media != Media::Ssd {
        s.wear_used = None;
        s.wear_source = None;
    }
    s
}

fn build_rows(p: &Parsed, raw: &RawDrive, vendor: Vendor, media: Media) -> SmartState {
    let limit = temperature_limit(media);
    if let Some(h) = &p.nvme_health {
        let mut rows = Vec::new();
        let mut row = |key: &str, value: Value, status: RowStatus| {
            rows.push(SmartRow {
                key: format!("nvme.{key}"),
                id: None,
                value: Some(value),
                status,
                ata: None,
            })
        };
        let cw_status = if h.failure_bits() != 0 {
            RowStatus::Bad
        } else if h.critical_warning & CW_TEMPERATURE != 0 {
            RowStatus::Info
        } else {
            RowStatus::Ok
        };
        row(
            "criticalWarning",
            Value::Flags(u32::from(h.critical_warning)),
            cw_status,
        );
        if let Some(t) = h.temperature_c() {
            let st = if t >= limit {
                RowStatus::Info
            } else {
                RowStatus::Ok
            };
            row("temperature", Value::Celsius(t), st);
        }
        let spare_st = if h.spare_below_threshold() {
            RowStatus::Bad
        } else {
            RowStatus::Ok
        };
        row(
            "availableSpare",
            Value::Percent(u32::from(h.available_spare)),
            spare_st,
        );
        row(
            "spareThreshold",
            Value::Percent(u32::from(h.spare_threshold)),
            RowStatus::Ok,
        );
        let used_st = if h.percentage_used >= 90 {
            RowStatus::Caution
        } else {
            RowStatus::Ok
        };
        row(
            "percentageUsed",
            Value::Percent(u32::from(h.percentage_used)),
            used_st,
        );
        row(
            "dataUnitsRead",
            Value::Bytes(sat(h.bytes_read())),
            RowStatus::Ok,
        );
        row(
            "dataUnitsWritten",
            Value::Bytes(sat(h.bytes_written())),
            RowStatus::Ok,
        );
        row("hostReads", Value::Count(sat(h.host_reads)), RowStatus::Ok);
        row(
            "hostWrites",
            Value::Count(sat(h.host_writes)),
            RowStatus::Ok,
        );
        row(
            "controllerBusyTime",
            Value::Minutes(sat(h.controller_busy_minutes)),
            RowStatus::Ok,
        );
        row(
            "powerCycles",
            Value::Count(sat(h.power_cycles)),
            RowStatus::Ok,
        );
        row(
            "powerOnHours",
            Value::Hours(sat(h.power_on_hours)),
            RowStatus::Ok,
        );
        row(
            "unsafeShutdowns",
            Value::Count(sat(h.unsafe_shutdowns)),
            RowStatus::Ok,
        );
        let me_st = if h.media_errors > 0 {
            RowStatus::Caution
        } else {
            RowStatus::Ok
        };
        row("mediaErrors", Value::Count(sat(h.media_errors)), me_st);
        row(
            "errorLogEntries",
            Value::Count(sat(h.error_log_entries)),
            RowStatus::Ok,
        );
        row(
            "warningTempTime",
            Value::Minutes(u64::from(h.warning_temp_minutes)),
            RowStatus::Ok,
        );
        row(
            "criticalTempTime",
            Value::Minutes(u64::from(h.critical_temp_minutes)),
            RowStatus::Ok,
        );
        for (i, k) in h.sensors_k.iter().enumerate() {
            if let Some(c) = crate::nvme::health::kelvin_to_celsius(*k) {
                rows.push(SmartRow {
                    key: "nvme.tempSensor".into(),
                    id: Some(i as u8 + 1),
                    value: Some(Value::Celsius(c)),
                    status: RowStatus::Ok,
                    ata: None,
                });
            }
        }
        return SmartState::Available {
            source: "nvme".into(),
            rows,
        };
    }

    if let Some(s) = &p.ata_smart {
        let logical = p
            .ata_id
            .as_ref()
            .map(|a| a.logical_sector_size)
            .unwrap_or(512);
        let unit = host_write_unit(vendor, media == Media::Ssd);
        let rows = s
            .attributes
            .iter()
            .map(|a| {
                let kind = raw_kind(a.id, vendor);
                let value = match kind {
                    RawKind::Count => Value::Count(a.raw32()),
                    RawKind::Hours => Value::Hours(a.raw32()),
                    RawKind::Celsius => Value::Celsius(i32::from(a.raw[0])),
                    RawKind::HostIo => match unit {
                        Some(u) => Value::Bytes(a.raw48().saturating_mul(unit_bytes(u, logical))),
                        None => Value::Raw(a.raw48()),
                    },
                    RawKind::LifePercent if a.current <= 100 => {
                        Value::Percent(u32::from(a.current))
                    }
                    _ => Value::Raw(a.raw48()),
                };
                let status = if a.failing_now() {
                    RowStatus::Bad
                } else if CAUTION_COUNTERS.contains(&a.id) && a.raw32() > 0 {
                    RowStatus::Caution
                } else if a.failed_in_past() {
                    RowStatus::Info
                } else {
                    RowStatus::Ok
                };
                SmartRow {
                    key: attr_key(a.id, vendor),
                    id: Some(a.id),
                    value: Some(value),
                    status,
                    ata: Some(AtaDetail {
                        current: a.current,
                        worst: a.worst,
                        threshold: a.threshold,
                        raw: a.raw48(),
                        raw_hex: to_hex(&a.raw.iter().rev().copied().collect::<Vec<_>>())
                            .to_uppercase(),
                        flags: a.flags,
                        prefailure: a.prefailure(),
                    }),
                }
            })
            .collect();
        return SmartState::Available {
            source: "ata".into(),
            rows,
        };
    }

    // WMI fallback.
    let w = raw.wmi.clone().unwrap_or_default();
    let mut rows = Vec::new();
    let mut push = |key: &str, v: Option<Value>| {
        if let Some(v) = v {
            rows.push(SmartRow {
                key: format!("wmi.{key}"),
                id: None,
                value: Some(v),
                status: RowStatus::Ok,
                ata: None,
            });
        }
    };
    push(
        "temperature",
        w.temperature.map(|t| Value::Celsius(t as i32)),
    );
    push(
        "temperatureMax",
        w.temperature_max.map(|t| Value::Celsius(t as i32)),
    );
    push("wear", w.wear.map(|t| Value::Percent(u32::from(t))));
    push(
        "powerOnHours",
        w.power_on_hours.map(|t| Value::Hours(u64::from(t))),
    );
    push(
        "readErrorsUncorrected",
        w.read_errors_uncorrected.map(Value::Count),
    );
    push("readErrorsTotal", w.read_errors_total.map(Value::Count));
    push(
        "writeErrorsUncorrected",
        w.write_errors_uncorrected.map(Value::Count),
    );
    push(
        "startStopCycles",
        w.start_stop_cycles.map(|t| Value::Count(u64::from(t))),
    );
    push(
        "loadUnloadCycles",
        w.load_unload_cycles.map(|t| Value::Count(u64::from(t))),
    );
    SmartState::Available {
        source: "wmi".into(),
        rows,
    }
}

fn build_self_test(p: &Parsed, raw: &RawDrive) -> SelfTestInfo {
    let mut info = SelfTestInfo::default();
    if let Some(n) = &p.nvme_id {
        info.protocol = Some("nvme".into());
        info.supported = n.self_test_supported;
        info.short_minutes = Some(2);
        info.extended_minutes = n.extended_test_minutes.map(u32::from);
        if let Some(log) = raw
            .nvme
            .as_ref()
            .and_then(|r| r.selftest_log.as_deref())
            .and_then(parse_nvme_log)
        {
            if log.current_operation == 1 || log.current_operation == 2 {
                info.running = Some(RunningTest {
                    kind: Some(
                        if log.current_operation == 1 {
                            "short"
                        } else {
                            "extended"
                        }
                        .into(),
                    ),
                    progress_percent: log.current_completion.min(100),
                });
            }
            info.log = log
                .results
                .iter()
                .map(|r| SelfTestEntry {
                    kind: r.kind.clone(),
                    status: result_key(r.result).into(),
                    failed: matches!(r.result, 5..=7),
                    power_on_hours: r.power_on_hours,
                    failing_lba: r.failing_lba,
                })
                .collect();
        }
        return info;
    }
    if let (Some(id), None) = (&p.ata_id, &p.ata_smart) {
        if ata_busy(raw) {
            info.protocol = Some("ata".into());
            info.supported = id.self_test_supported;
            info.busy = true;
        }
        return info;
    }
    if let (Some(id), Some(s)) = (&p.ata_id, &p.ata_smart) {
        info.protocol = Some("ata".into());
        info.supported = id.self_test_supported || s.self_test_supported();
        info.short_minutes = s.short_test_minutes.map(u32::from);
        info.extended_minutes = s.extended_test_minutes.map(u32::from);
        match decode_self_test_exec(s.self_test_status) {
            AtaSelfTestExec::InProgress { remaining_percent } => {
                info.running = Some(RunningTest {
                    kind: None,
                    progress_percent: 100u8.saturating_sub(remaining_percent),
                })
            }
            AtaSelfTestExec::Completed => info.last_status = Some("ok".into()),
            AtaSelfTestExec::AbortedByHost => info.last_status = Some("aborted_host".into()),
            AtaSelfTestExec::Interrupted => info.last_status = Some("interrupted".into()),
            AtaSelfTestExec::Failed { code } => info.last_status = Some(status_key(code).into()),
            AtaSelfTestExec::Unknown { .. } => {}
        }
        let ata = raw.ata.as_ref();
        let entries = match (
            ata.and_then(|a| a.selftest_log.as_deref()),
            ata.and_then(|a| a.selftest_log_ext.as_deref()),
        ) {
            (Some(b), _) => Some(parse_ata_log(b)),
            (None, Some(b)) => Some(parse_ext_self_test_log(b)),
            (None, None) => None,
        };
        info.log_unavailable = info.supported
            && entries.is_none()
            && raw.notes.iter().any(|n| n.contains(":selftest_log"));
        if let Some(entries) = entries {
            info.log = entries
                .into_iter()
                .map(|e| SelfTestEntry {
                    failed: (3..=8).contains(&e.status),
                    status: status_key(e.status).into(),
                    kind: e.kind,
                    power_on_hours: u64::from(e.power_on_hours),
                    failing_lba: e.failing_lba.map(u64::from),
                })
                .collect();
        }
    }
    info
}

/// Analyses a whole raw scan.
pub fn analyze_scan(raw: &RawScan, demo: bool) -> ScanReport {
    ScanReport {
        created: raw.created,
        elevated: raw.elevated,
        demo,
        drives: raw.drives.iter().map(analyze).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ata::smart::SmartStatus;
    use crate::synth::*;

    /// IDENTIFY and SMART RETURN STATUS answer, SMART READ DATA is aborted:
    /// what a WD5000AAKX reported during its short self-test.
    fn busy_drive(notes: &[&str]) -> RawDrive {
        RawDrive {
            disk_number: 1,
            ata: Some(AtaRaw {
                transport: "ata_pass_through".into(),
                identify: Some(AtaIdentifyBuilder::new("M", "S", "F").hdd(7200).build()),
                smart_status: Some(SmartStatus::Passed),
                ..Default::default()
            }),
            notes: notes.iter().map(|n| n.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn aborted_smart_read_counts_as_busy() {
        let r = analyze(&busy_drive(&[
            "ata_pass_through:smart_data:ata_error=04",
            "ata_pass_through:selftest_log:ata_error=04",
        ]));
        assert_eq!(
            r.smart,
            SmartState::Unavailable {
                reason: "busy".into()
            }
        );
        assert!(r.self_test.busy);
        assert!(r.self_test.supported);
        assert_eq!(r.self_test.protocol.as_deref(), Some("ata"));
        assert!(r.self_test.running.is_none());
    }

    #[test]
    fn refused_selftest_log_is_reported() {
        let (d, t) = SmartBuilder::new().attr(9, 0x32, 100, 100, 0, 100).build();
        let mut raw = busy_drive(&["ata_pass_through:selftest_log:ata_error=04"]);
        let a = raw.ata.as_mut().unwrap();
        a.smart_data = Some(d);
        a.smart_thresholds = Some(t);
        let r = analyze(&raw);
        assert!(!r.self_test.busy);
        assert!(r.self_test.log_unavailable);
        assert!(r.self_test.log.is_empty());
    }

    #[test]
    fn missing_status_is_not_busy() {
        let mut raw = busy_drive(&["ata_pass_through:smart_data:ata_error=04"]);
        raw.ata.as_mut().unwrap().smart_status = None;
        let r = analyze(&raw);
        assert!(!r.self_test.busy && !r.self_test.supported);
        assert_ne!(
            r.smart,
            SmartState::Unavailable {
                reason: "busy".into()
            }
        );
    }
}
