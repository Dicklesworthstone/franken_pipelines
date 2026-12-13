//! BD-308. A verified byte transfer can still share the primary's failure domain.
//! Use the OS mount registration for evidence. Never resolve a caller's host
//! name over the network or treat a second local volume as a remote server.

use std::fs::File;
use std::path::Path;

use super::EvidenceRecoveryBundle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackupPlacement {
    SameDevice,
    DomainMismatch,
    Unconfirmed,
    RemoteMount,
}

impl BackupPlacement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SameDevice => "same_device",
            Self::DomainMismatch => "domain_mismatch",
            Self::Unconfirmed => "unconfirmed",
            Self::RemoteMount => "remote_mount",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SameDevice => "copy shares the primary device",
            Self::DomainMismatch => "requested host differs from the bundle",
            Self::Unconfirmed => "separate host and device unconfirmed",
            Self::RemoteMount => "distinct device on a matching remote mount",
        }
    }

    /// Observe the open destination relative to this primary. Lost or
    /// unavailable host information never prevents a byte-level restore.
    pub fn observe(
        primary: &Path, path: &Path, destination: &File, bundle: &EvidenceRecoveryBundle, domain: &str,
    ) -> Self {
        if domain.trim() != bundle.failure_domain_id {
            return Self::DomainMismatch;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if !matches!(super::is_real_dir_present(primary), Ok(true))
                || super::check_locked_directory(path, destination).is_err()
            {
                return Self::Unconfirmed;
            }
            let Ok(source) = File::open(primary) else { return Self::Unconfirmed };
            let (Ok(src), Ok(dst)) = (source.metadata(), destination.metadata()) else {
                return Self::Unconfirmed;
            };
            if !src.is_dir() || !dst.is_dir() {
                return Self::Unconfirmed;
            }
            if src.dev() == dst.dev() {
                return Self::SameDevice;
            }
            #[cfg(target_os = "linux")]
            if linux::remote_mount(&source, destination, domain.trim()) == Some(true)
                && super::check_locked_directory(primary, &source).is_ok()
                && super::check_locked_directory(path, destination).is_ok()
            {
                return Self::RemoteMount;
            }
        }
        Self::Unconfirmed
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::{self, File};
    use std::net::IpAddr;
    use std::os::fd::AsRawFd;
    use std::path::Path;

    fn mount_id(dir: &File) -> Option<u64> {
        let info = fs::read_to_string(format!("/proc/self/fdinfo/{}", dir.as_raw_fd())).ok()?;
        info.lines().find_map(|line| line.strip_prefix("mnt_id:")?.trim().parse().ok())
    }

    pub(super) fn remote_mount(source: &File, target: &File, domain: &str) -> Option<bool> {
        let primary = fs::read_link(format!("/proc/self/fd/{}", source.as_raw_fd())).ok()?;
        let mounts = fs::read_to_string("/proc/self/mountinfo").ok()?;
        let peer = mounted_server(&mounts, mount_id(source)?, &primary, mount_id(target)?, domain)?;
        let local = nix::ifaddrs::getifaddrs().ok()?.filter_map(|interface| {
            let addr = interface.address?;
            addr.as_sockaddr_in().map(|v| IpAddr::V4(v.ip()))
                .or_else(|| addr.as_sockaddr_in6().map(|v| IpAddr::V6(v.ip()).to_canonical()))
        });
        Some(is_remote(peer, local))
    }

    fn is_remote(peer: IpAddr, local: impl Iterator<Item = IpAddr>) -> bool {
        if peer.is_unspecified() || peer.is_multicast() || peer.is_loopback()
            || matches!(peer, IpAddr::V4(ip) if ip.is_broadcast() || ip.is_link_local() || ip.octets()[0] == 0)
            || matches!(peer, IpAddr::V6(ip) if ip.is_unicast_link_local())
        {
            return false;
        }
        let mut observed = false;
        for addr in local {
            if peer == addr {
                return false;
            }
            observed |= peer.is_ipv4() == addr.is_ipv4() && !addr.is_loopback() && !addr.is_unspecified();
        }
        observed
    }

    // Select by the open descriptor's mount ID, never a path prefix. Mixed
    // mounts below a share could place one of the sealed files back on the
    // primary. Unknown primary backends could themselves be remote shares.
    fn mounted_server(mounts: &str, source: u64, primary: &Path, target: u64, domain: &str) -> Option<IpAddr> {
        let mut local_source = false;
        let mut peer = None;
        for line in mounts.lines() {
            let mut fields = line.split_ascii_whitespace();
            let id = fields.next()?.parse::<u64>().ok()?;
            let parent = fields.next()?.parse::<u64>().ok()?;
            if parent == target {
                return None;
            }
            if parent == source && id != source {
                // A local data root with its ledger or CAS on a different
                // mount cannot establish independence from the target.
                let path = fields.nth(2)?.replace(r"\040", " ").replace(r"\011", "\t")
                    .replace(r"\012", "\n").replace(r"\134", "\\");
                if Path::new(&path).starts_with(primary) {
                    return None;
                }
            }
            if id != source && id != target {
                continue;
            }
            let (_, registration) = line.split_once(" - ")?;
            let mut parts = registration.split_ascii_whitespace();
            let kind = parts.next()?;
            if id == source {
                local_source = matches!(kind, "ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "zfs" | "f2fs");
                continue;
            }
            let share = parts.next()?;
            let server = match kind {
                "nfs" | "nfs4" => share.split_once(":/")?.0,
                "cifs" | "smb3" => share.strip_prefix("//")?.split_once('/')?.0,
                _ => return None,
            };
            let address = parts.next()?.split(',').find_map(|opt| opt.strip_prefix("addr="))?;
            let ip = address.parse::<IpAddr>().ok()?.to_canonical();
            if domain.is_empty() || !(server.eq_ignore_ascii_case(domain) || domain.parse::<IpAddr>() == Ok(ip)) {
                return None;
            }
            peer = Some(ip);
        }
        if local_source { peer } else { None }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn placement_binds_both_mounts_and_rejects_local_servers() {
            let mounted_server = |rows: &str, src, dst, name: &str| {
                super::mounted_server(rows, src, Path::new("/data/live store"), dst, name)
            };
            let source = "31 1 8:2 / /data rw - ext4 /dev/sda2 rw\n";
            let network = "42 1 0:5 / /archive rw shared:3 - nfs4 vault:/store rw,addr=192.0.2.9\n";
            let mounts = format!("{source}{network}");
            let server: IpAddr = "192.0.2.9".parse().unwrap();
            let client: IpAddr = "192.0.2.10".parse().unwrap();
            assert_eq!(mounted_server(&mounts, 31, 42, "vault"), Some(server));
            assert_eq!(mounted_server(&mounts, 31, 42, "192.0.2.9"), Some(server));
            let smb = format!("{source}42 1 0:7 / /copy rw - cifs //vault/cuts rw,addr=192.0.2.9\n");
            assert_eq!(mounted_server(&smb, 31, 42, "vault"), Some(server));
            assert_eq!(mounted_server(&mounts, 31, 42, "different"), None);
            assert_eq!(mounted_server(&mounts, 31, 41, "vault"), None);
            assert_eq!(mounted_server(network, 31, 42, "vault"), None);
            assert_eq!(mounted_server(&mounts.replace("ext4", "nfs"), 31, 42, "vault"), None);
            assert_eq!(mounted_server(&mounts.replace("nfs4", "ext4"), 31, 42, "vault"), None);
            assert_eq!(mounted_server(&mounts.replace("addr=", "clientaddr="), 31, 42, "vault"), None);
            let mixed = format!("{mounts}49 42 8:2 /cas /archive/cas rw - ext4 /dev/sda2 rw\n");
            assert_eq!(mounted_server(&mixed, 31, 42, "vault"), None);
            let mixed = format!("{mounts}50 31 0:5 / /data/live\\040store/ledger rw - nfs4 vault:/data rw\n");
            assert_eq!(mounted_server(&mixed, 31, 42, "vault"), None);
            assert!(is_remote(server, [client].into_iter()));
            assert!(!is_remote(server, [client, server].into_iter()));
            assert!(!is_remote(server, std::iter::empty()));
            assert!(!is_remote("127.0.0.1".parse().unwrap(), [client].into_iter()));
        }
    }
}
