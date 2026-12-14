//! Health assessment: Good / Caution / Bad with plain-language reasons.
//!
//! Rules (in this order of severity):
//!
//! Bad
//! * the drive reports a failure itself (SMART RETURN STATUS "failing", or an
//!   NVMe critical warning bit other than the temperature bit),
//! * an ATA attribute is at or below its non-zero vendor threshold,
//! * NVMe available spare is below its threshold.
//!
//! Caution
//! * reallocated (05), pending (C5) or uncorrectable (C6) sectors > 0,
//! * reported uncorrectable errors (BB) > 0,
//! * NVMe media errors > 0,
//! * wear >= 90 %.
//!
//! Temperature never changes the status; it gets its own notice
//! (HDD from 55 °C, SSD from 70 °C).

use crate::ata::smart::{SmartData, SmartStatus};
use crate::attrdb::attr_key;
use crate::model::{Assessment, Health, Media, Reason, Summary, TempNotice, WmiCounters};
use crate::nvme::health::{
    NvmeHealth, CW_PMR_READ_ONLY, CW_READ_ONLY, CW_RELIABILITY, CW_SPARE, CW_VOLATILE_BACKUP,
};
use crate::vendor::Vendor;

pub const HDD_TEMP_LIMIT: i32 = 55;
pub const SSD_TEMP_LIMIT: i32 = 70;
pub const WEAR_CAUTION: u32 = 90;

pub fn temperature_limit(media: Media) -> i32 {
    match media {
        Media::Hdd => HDD_TEMP_LIMIT,
        _ => SSD_TEMP_LIMIT,
    }
}

/// Everything the rules look at.
pub struct AssessInput<'a> {
    pub media: Media,
    pub vendor: Vendor,
    pub ata_smart: Option<&'a SmartData>,
    pub ata_status: Option<SmartStatus>,
    pub nvme: Option<&'a NvmeHealth>,
    pub wmi: Option<&'a WmiCounters>,
    pub summary: &'a Summary,
    /// Set when no SMART source at all was readable.
    pub unavailable: Option<&'a str>,
}

fn sat_u64(v: u128) -> u64 {
    u64::try_from(v).unwrap_or(u64::MAX)
}

pub fn assess(inp: &AssessInput) -> Assessment {
    let mut reasons: Vec<Reason> = Vec::new();

    if let Some(why) = inp.unavailable {
        return Assessment {
            health: Health::Unknown,
            percent: None,
            reasons: vec![Reason::new("no_smart", Health::Unknown).with("why", why)],
            temperature: temp_notice(inp.media, inp.summary.temperature_c),
        };
    }

    // ---- Bad ---------------------------------------------------------------
    if inp.ata_status == Some(SmartStatus::Failing) {
        reasons.push(Reason::new("ata_status_failing", Health::Bad));
    }
    if let Some(s) = inp.ata_smart {
        for a in s.attributes.iter().filter(|a| a.failing_now()) {
            reasons.push(
                Reason::new("attr_failing", Health::Bad)
                    .with("id", a.id)
                    .with("attr", attr_key(a.id, inp.vendor))
                    .with("current", a.current)
                    .with("threshold", a.threshold.unwrap_or(0)),
            );
        }
    }
    if let Some(h) = inp.nvme {
        let bits = h.failure_bits();
        let spare_below = h.spare_below_threshold();
        if spare_below {
            reasons.push(
                Reason::new("nvme_spare_below", Health::Bad)
                    .with("spare", h.available_spare)
                    .with("threshold", h.spare_threshold),
            );
        }
        for (bit, key) in [
            (CW_SPARE, "nvme_cw_spare"),
            (CW_RELIABILITY, "nvme_cw_reliability"),
            (CW_READ_ONLY, "nvme_cw_read_only"),
            (CW_VOLATILE_BACKUP, "nvme_cw_backup"),
            (CW_PMR_READ_ONLY, "nvme_cw_pmr"),
        ] {
            // The spare bit says the same as the spare rule; report it once.
            if bits & bit != 0 && !(bit == CW_SPARE && spare_below) {
                reasons.push(Reason::new(key, Health::Bad));
            }
        }
    }

    // ---- Caution -----------------------------------------------------------
    if let Some(s) = inp.ata_smart {
        for (id, key) in [
            (5u8, "reallocated"),
            (197, "pending"),
            (198, "uncorrectable"),
            (187, "reported_uncorrectable"),
        ] {
            if let Some(a) = s.attribute(id) {
                let n = a.raw32();
                if n > 0 {
                    reasons.push(Reason::new(key, Health::Caution).with("count", n));
                }
            }
        }
    }
    if let Some(h) = inp.nvme {
        if h.media_errors > 0 {
            reasons.push(
                Reason::new("nvme_media_errors", Health::Caution)
                    .with("count", sat_u64(h.media_errors)),
            );
        }
    }
    let wear = if inp.media == Media::Ssd {
        inp.summary.wear_used
    } else {
        None
    };
    if let Some(w) = wear {
        if w >= WEAR_CAUTION {
            reasons.push(Reason::new("worn", Health::Caution).with("used", w));
        }
    }

    let mut health = reasons
        .iter()
        .map(|r| r.severity)
        .max()
        .unwrap_or(Health::Good);
    if health == Health::Unknown {
        health = Health::Good;
    }

    if health == Health::Good {
        let only_wmi = inp.ata_smart.is_none() && inp.nvme.is_none() && inp.wmi.is_some();
        if only_wmi {
            reasons.push(Reason::new("limited_data", Health::Good));
        } else {
            reasons.push(Reason::new("all_ok", Health::Good));
        }
    }
    // Most severe first.
    reasons.sort_by_key(|r| std::cmp::Reverse(r.severity));

    Assessment {
        health,
        percent: wear.map(|w| 100u32.saturating_sub(w) as u8),
        reasons,
        temperature: temp_notice(inp.media, inp.summary.temperature_c),
    }
}

fn temp_notice(media: Media, t: Option<i32>) -> Option<TempNotice> {
    let limit = temperature_limit(media);
    match t {
        Some(c) if c >= limit => Some(TempNotice { celsius: c, limit }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ata::smart::parse_smart_data;
    use crate::nvme::health::{parse_health_log, CW_TEMPERATURE};
    use crate::synth::{NvmeHealthBuilder, SmartBuilder};

    fn ata(b: SmartBuilder) -> SmartData {
        let (d, t) = b.build();
        parse_smart_data(&d, Some(&t)).unwrap()
    }

    fn healthy_ata() -> SmartBuilder {
        SmartBuilder::new()
            .attr(5, 0x33, 100, 100, 10, 0)
            .attr(9, 0x32, 99, 99, 0, 1000)
            .attr(197, 0x12, 100, 100, 0, 0)
            .attr(198, 0x10, 100, 100, 0, 0)
    }

    fn run_ata(s: &SmartData, status: SmartStatus, media: Media, wear: Option<u32>) -> Assessment {
        let summary = Summary {
            wear_used: wear,
            ..Default::default()
        };
        assess(&AssessInput {
            media,
            vendor: Vendor::Other,
            ata_smart: Some(s),
            ata_status: Some(status),
            nvme: None,
            wmi: None,
            summary: &summary,
            unavailable: None,
        })
    }

    fn run_nvme(h: &NvmeHealth, temp: Option<i32>) -> Assessment {
        let summary = Summary {
            wear_used: Some(u32::from(h.percentage_used)),
            temperature_c: temp,
            ..Default::default()
        };
        assess(&AssessInput {
            media: Media::Ssd,
            vendor: Vendor::Other,
            ata_smart: None,
            ata_status: None,
            nvme: Some(h),
            wmi: None,
            summary: &summary,
            unavailable: None,
        })
    }

    fn keys(a: &Assessment) -> Vec<&str> {
        a.reasons.iter().map(|r| r.key.as_str()).collect()
    }

    #[test]
    fn healthy_ata_is_good() {
        let a = run_ata(
            &ata(healthy_ata()),
            SmartStatus::Passed,
            Media::Ssd,
            Some(3),
        );
        assert_eq!(a.health, Health::Good);
        assert_eq!(a.percent, Some(97));
        assert_eq!(keys(&a), ["all_ok"]);
    }

    #[test]
    fn rule_return_status_failing_is_bad() {
        let a = run_ata(&ata(healthy_ata()), SmartStatus::Failing, Media::Hdd, None);
        assert_eq!(a.health, Health::Bad);
        assert_eq!(keys(&a), ["ata_status_failing"]);
    }

    #[test]
    fn rule_attribute_at_threshold_is_bad() {
        let s = ata(SmartBuilder::new().attr(5, 0x33, 10, 10, 10, 0));
        let a = run_ata(&s, SmartStatus::Passed, Media::Hdd, None);
        assert_eq!(a.health, Health::Bad);
        assert_eq!(a.reasons[0].key, "attr_failing");
        assert_eq!(a.reasons[0].params["id"], 5);
        assert_eq!(a.reasons[0].params["threshold"], 10);
    }

    #[test]
    fn rule_attribute_with_zero_threshold_never_bad() {
        let s = ata(SmartBuilder::new().attr(9, 0x32, 1, 1, 0, 0));
        assert_eq!(
            run_ata(&s, SmartStatus::Passed, Media::Hdd, None).health,
            Health::Good
        );
    }

    #[test]
    fn rule_reallocated_pending_uncorrectable_reported_are_caution() {
        for (id, key) in [
            (5u8, "reallocated"),
            (197, "pending"),
            (198, "uncorrectable"),
            (187, "reported_uncorrectable"),
        ] {
            let s = ata(SmartBuilder::new().attr(id, 0x32, 100, 100, 0, 2));
            let a = run_ata(&s, SmartStatus::Passed, Media::Hdd, None);
            assert_eq!(a.health, Health::Caution, "{key}");
            assert_eq!(keys(&a), [key]);
            assert_eq!(a.reasons[0].params["count"], 2);
        }
    }

    #[test]
    fn caution_counters_ignore_upper_raw_bytes() {
        // Vendor data in bytes 4-5 of attribute 5 must not count as sectors.
        let s = ata(SmartBuilder::new().attr(5, 0x33, 100, 100, 10, 0x0001_0000_0000));
        assert_eq!(
            run_ata(&s, SmartStatus::Passed, Media::Hdd, None).health,
            Health::Good
        );
    }

    #[test]
    fn rule_wear_90_is_caution_and_percent_is_clamped() {
        let s = ata(healthy_ata());
        let a = run_ata(&s, SmartStatus::Passed, Media::Ssd, Some(90));
        assert_eq!(a.health, Health::Caution);
        assert_eq!(a.percent, Some(10));
        let a = run_ata(&s, SmartStatus::Passed, Media::Ssd, Some(89));
        assert_eq!(a.health, Health::Good);
        let a = run_ata(&s, SmartStatus::Passed, Media::Ssd, Some(140));
        assert_eq!(a.percent, Some(0));
    }

    #[test]
    fn hdd_gets_no_percent() {
        let a = run_ata(
            &ata(healthy_ata()),
            SmartStatus::Passed,
            Media::Hdd,
            Some(50),
        );
        assert_eq!(a.percent, None);
    }

    #[test]
    fn bad_wins_over_caution() {
        let s = ata(SmartBuilder::new()
            .attr(5, 0x33, 5, 5, 10, 900)
            .attr(197, 0x12, 100, 100, 0, 4));
        let a = run_ata(&s, SmartStatus::Passed, Media::Hdd, None);
        assert_eq!(a.health, Health::Bad);
        assert_eq!(keys(&a), ["attr_failing", "reallocated", "pending"]);
    }

    #[test]
    fn rule_nvme_critical_warning_is_bad_except_temperature() {
        let h = parse_health_log(
            &NvmeHealthBuilder::new()
                .critical_warning(CW_TEMPERATURE)
                .build(),
        )
        .unwrap();
        assert_eq!(run_nvme(&h, Some(80)).health, Health::Good);
        let h = parse_health_log(
            &NvmeHealthBuilder::new()
                .critical_warning(CW_RELIABILITY)
                .build(),
        )
        .unwrap();
        let a = run_nvme(&h, None);
        assert_eq!(a.health, Health::Bad);
        assert_eq!(keys(&a), ["nvme_cw_reliability"]);
        let h = parse_health_log(
            &NvmeHealthBuilder::new()
                .critical_warning(CW_READ_ONLY)
                .build(),
        )
        .unwrap();
        assert_eq!(keys(&run_nvme(&h, None)), ["nvme_cw_read_only"]);
    }

    #[test]
    fn rule_nvme_spare_below_threshold_is_bad() {
        let h = parse_health_log(
            &NvmeHealthBuilder::new()
                .spare(4, 10)
                .critical_warning(CW_SPARE)
                .build(),
        )
        .unwrap();
        let a = run_nvme(&h, None);
        assert_eq!(a.health, Health::Bad);
        assert_eq!(keys(&a), ["nvme_spare_below"]);
    }

    #[test]
    fn rule_nvme_media_errors_are_caution() {
        let h = parse_health_log(&NvmeHealthBuilder::new().media_errors(3).build()).unwrap();
        let a = run_nvme(&h, None);
        assert_eq!(a.health, Health::Caution);
        assert_eq!(a.reasons[0].params["count"], 3);
    }

    #[test]
    fn temperature_is_a_separate_notice() {
        let h = parse_health_log(&NvmeHealthBuilder::new().build()).unwrap();
        let a = run_nvme(&h, Some(70));
        assert_eq!(a.health, Health::Good);
        assert_eq!(
            a.temperature,
            Some(TempNotice {
                celsius: 70,
                limit: 70
            })
        );
        assert_eq!(run_nvme(&h, Some(69)).temperature, None);

        let s = ata(healthy_ata());
        let summary = Summary {
            temperature_c: Some(55),
            ..Default::default()
        };
        let a = assess(&AssessInput {
            media: Media::Hdd,
            vendor: Vendor::Other,
            ata_smart: Some(&s),
            ata_status: Some(SmartStatus::Passed),
            nvme: None,
            wmi: None,
            summary: &summary,
            unavailable: None,
        });
        assert_eq!(a.temperature.unwrap().limit, 55);
    }

    #[test]
    fn unavailable_is_unknown() {
        let summary = Summary::default();
        let a = assess(&AssessInput {
            media: Media::Unknown,
            vendor: Vendor::Other,
            ata_smart: None,
            ata_status: None,
            nvme: None,
            wmi: None,
            summary: &summary,
            unavailable: Some("raid"),
        });
        assert_eq!(a.health, Health::Unknown);
        assert_eq!(a.reasons[0].params["why"], "raid");
    }
}
