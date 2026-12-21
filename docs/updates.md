# Updates and the signing key

From 1.1.0 on, the installed DirtyDisk looks for a new release once a day (Settings → Updates, on by default) and offers to install it. It asks for `https://github.com/Slide789/DirtyDisk/releases/latest/download/latest.json`, the small file that every release carries. Nothing about the drives is sent.

The installer of each release is signed with a private key. The app holds the matching public key (`plugins.updater.pubkey` in `src-tauri/tauri.conf.json`) and refuses any download whose signature does not match it. That is why the repository can be public: the public key is meant to be seen, and the private key never enters the repository.

The portable exe does not update itself. When a new version is out it shows the download page instead.

## Where the keys live

| What | Where |
| --- | --- |
| Public key | `src-tauri/tauri.conf.json`, in the repository |
| Private key | GitHub secret `TAURI_SIGNING_PRIVATE_KEY`, plus a backup copy offline |
| Its password | GitHub secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, plus the backup |

GitHub secrets cannot be read back, not even by the repository owner, and workflow logs mask them. Workflows started from forks do not get them.

## Creating the keys (once)

On your own computer, in the repository folder:

```
npm run tauri signer generate -- -w "%USERPROFILE%\.tauri\dirtydisk.key"
```

Pick a password when asked. This writes `dirtydisk.key` (private) and `dirtydisk.key.pub` (public) to `%USERPROFILE%\.tauri\`, outside the repository.

1. Open the repository on GitHub: Settings → Secrets and variables → Actions → New repository secret.
2. Name `TAURI_SIGNING_PRIVATE_KEY`, value: the full content of `dirtydisk.key`.
3. Name `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, value: the password.
4. Put the content of `dirtydisk.key.pub` into `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`.
5. Back up `dirtydisk.key` and the password somewhere safe (a password manager works). If the key is lost, installed copies can no longer be updated automatically and have to be reinstalled by hand once.

The release workflow stops with a clear error if the secret or the public key is missing, so no unsigned update can go out by mistake.

## If the private key leaks

Make a new key pair, replace both secrets and the public key, and release. Copies that still hold the old public key will only accept updates signed with the old key, so tell users to install that release by hand.
