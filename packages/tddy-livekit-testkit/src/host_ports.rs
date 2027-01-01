//! The host ports of a LiveKit container, claimed for as long as the container lives.
//!
//! LiveKit tells its clients the port numbers it listens on inside the container, so each port must
//! have the same number on the host, and the number must be known before the container is created.
//! Docker can therefore not pick it (`-p 0:7880`), and it binds the port only seconds after it was
//! picked. Two rules keep the port free in between:
//!
//! - It lies below the ports this host hands out by itself, so no other program is given it by chance.
//! - Its block is claimed by a listener on the block's first port. Another testkit, in this process or
//!   in any other, skips a block whose first port is held.

use std::io::ErrorKind;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::ops::Range;

use anyhow::{bail, Context, Result};

/// The ports that testkits take their blocks from, as far as the host does not hand them out itself.
/// 20000-29999 is left to the web component runs, which claim theirs there in the same way
/// (`bazel/web-component-port.mjs`).
const TESTKIT_PORTS: Range<u16> = 10_000..20_000;
/// One block: the claim, then the ports for signalling, ICE over TCP and ICE over UDP.
const BLOCK_SIZE: u16 = 4;

/// The host ports a LiveKit container is published on. They stay claimed until this is dropped.
#[derive(Debug)]
pub struct HostPorts {
    pub ws: u16,
    pub ice_tcp: u16,
    pub ice_udp: u16,
    _claim: TcpListener,
}

impl HostPorts {
    /// Claims three ports that nobody uses and that the host hands to no other program.
    ///
    /// Fails when the range of ports the host hands out cannot be read, or when no block is left.
    pub fn reserve() -> Result<Self> {
        let handed_out_from = first_port_handed_out()?;
        Self::reserve_in(testkit_ports_below(handed_out_from)?, random_number())
    }

    /// Claims the first usable block of `ports`, from block number `start` on and around.
    fn reserve_in(ports: Range<u16>, start: u64) -> Result<Self> {
        let blocks = (ports.end - ports.start) / BLOCK_SIZE;
        let first_tried = (start % u64::from(blocks)) as u16;
        for tried in 0..blocks {
            let block = (first_tried + tried) % blocks;
            if let Some(claimed) = Self::claim(ports.start + block * BLOCK_SIZE)? {
                return Ok(claimed);
            }
        }
        bail!(
            "no free ports for a LiveKit container: each of the {blocks} blocks in {}-{} is claimed \
             by another testkit or has a port in use",
            ports.start,
            ports.end - 1
        )
    }

    /// Claims the block that starts at `first`. None when it is claimed or one of its ports is in use.
    fn claim(first: u16) -> Result<Option<Self>> {
        let Some(claim) = unless_in_use(first, TcpListener::bind((Ipv4Addr::LOCALHOST, first)))?
        else {
            return Ok(None);
        };
        let claimed = Self {
            ws: first + 1,
            ice_tcp: first + 2,
            ice_udp: first + 3,
            _claim: claim,
        };
        let usable = is_free_tcp(claimed.ws)?
            && is_free_tcp(claimed.ice_tcp)?
            && is_free_udp(claimed.ice_udp)?;
        Ok(usable.then_some(claimed))
    }

    /// What the name of a container published on these ports starts with; a `-` and more follow.
    pub fn container_name_stem(&self) -> String {
        format!("testkit-livekit-{}", self.ws)
    }
}

/// Docker binds every interface. Loopback is asked as well, because macOS lets a program bind every
/// interface while another one listens on loopback, and the clients would then reach the other one.
const ASKED_ADDRESSES: [Ipv4Addr; 2] = [Ipv4Addr::UNSPECIFIED, Ipv4Addr::LOCALHOST];

fn is_free_tcp(port: u16) -> Result<bool> {
    for address in ASKED_ADDRESSES {
        if unless_in_use(port, TcpListener::bind((address, port)))?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn is_free_udp(port: u16) -> Result<bool> {
    for address in ASKED_ADDRESSES {
        if unless_in_use(port, UdpSocket::bind((address, port)))?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The socket, or None when `port` is in use. Any other refusal is an error.
fn unless_in_use<Socket>(port: u16, bound: std::io::Result<Socket>) -> Result<Option<Socket>> {
    match bound {
        Ok(socket) => Ok(Some(socket)),
        Err(error) if error.kind() == ErrorKind::AddrInUse => Ok(None),
        Err(error) => Err(error).with_context(|| format!("ask whether port {port} is free")),
    }
}

/// The testkits' ports that lie below `handed_out_from`. Fails when that leaves no whole block.
fn testkit_ports_below(handed_out_from: u16) -> Result<Range<u16>> {
    let end = TESTKIT_PORTS.end.min(handed_out_from);
    if end < TESTKIT_PORTS.start + BLOCK_SIZE {
        bail!(
            "no ports for a LiveKit container: this host hands out ports from {handed_out_from} on, \
             and the testkit takes them from {} up to there",
            TESTKIT_PORTS.start
        );
    }
    Ok(TESTKIT_PORTS.start..end)
}

/// The first of the ports that this host hands to a program that asks for any port.
fn first_port_handed_out() -> Result<u16> {
    let range = range_of_ports_handed_out()?;
    first_port_of(&range)
        .with_context(|| format!("read the ports this host hands out from {range:?}"))
}

#[cfg(target_os = "linux")]
fn range_of_ports_handed_out() -> Result<String> {
    const SETTING: &str = "/proc/sys/net/ipv4/ip_local_port_range";
    std::fs::read_to_string(SETTING).with_context(|| format!("read {SETTING}"))
}

#[cfg(target_os = "macos")]
fn range_of_ports_handed_out() -> Result<String> {
    let sysctl = std::process::Command::new("/usr/sbin/sysctl")
        .args([
            "-n",
            "net.inet.ip.portrange.first",
            "net.inet.ip.portrange.last",
        ])
        .output()
        .context("run sysctl for the ports this host hands out")?;
    if !sysctl.status.success() {
        bail!(
            "sysctl did not say which ports this host hands out: {}",
            String::from_utf8_lossy(&sysctl.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&sysctl.stdout).into_owned())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn range_of_ports_handed_out() -> Result<String> {
    bail!("the LiveKit testkit cannot tell which ports this operating system hands out")
}

/// The lower of the two ports in `range`, which Linux and macOS both write as two numbers.
fn first_port_of(range: &str) -> Result<u16> {
    let ports = range
        .split_whitespace()
        .map(str::parse)
        .collect::<std::result::Result<Vec<u16>, _>>()?;
    let [one, other] = ports[..] else {
        bail!("expected two ports");
    };
    Ok(one.min(other))
}

/// A number that differs between processes and between calls.
fn random_number() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    /// A claimed block that no other test and no testkit of this host uses while it is held, and the
    /// range that holds only that block.
    fn a_claimed_block() -> (HostPorts, Range<u16>) {
        let claimed = HostPorts::reserve().expect("claim a block");
        let first = claimed.ws - 1;
        (claimed, first..first + BLOCK_SIZE)
    }

    #[test]
    fn the_host_hands_none_of_the_ports_to_another_program() {
        let handed_out_from = first_port_handed_out().expect("read the host's range");

        let ports = HostPorts::reserve().expect("claim a block");

        assert!(
            [ports.ws, ports.ice_tcp, ports.ice_udp]
                .iter()
                .all(|port| *port < handed_out_from),
            "{ports:?} are in the range the host hands out, from {handed_out_from}"
        );
    }

    #[test]
    fn a_claimed_block_is_given_to_nobody_else() {
        let (_claimed, only_block) = a_claimed_block();

        let second = HostPorts::reserve_in(only_block, 0);

        let refusal = second.expect_err("the only block is claimed").to_string();
        assert!(
            refusal.contains("no free ports for a LiveKit container"),
            "{refusal}"
        );
    }

    /// Two free blocks side by side that belong to one test for as long as this lives.
    struct TwoFreeBlocks {
        ports: Range<u16>,
        _held: TcpListener,
    }

    impl TwoFreeBlocks {
        /// Held by a listener on the port before the blocks, which every other test asks for first.
        /// Below the testkits' own ports, so a testkit that starts meanwhile takes none of them.
        fn hold() -> Self {
            const PORTS: Range<u16> = 5_000..9_000;
            const SIZE: u16 = 1 + 2 * BLOCK_SIZE;
            PORTS
                .step_by(SIZE.into())
                .find_map(|before| {
                    let held = TcpListener::bind((Ipv4Addr::LOCALHOST, before)).ok()?;
                    let first = before + 1;
                    let free = [first, first + BLOCK_SIZE]
                        .iter()
                        .all(|block| matches!(HostPorts::claim(*block), Ok(Some(_))));
                    free.then(|| Self {
                        ports: first..first + 2 * BLOCK_SIZE,
                        _held: held,
                    })
                })
                .expect("two free blocks for a test")
        }

        fn first_block(&self) -> u16 {
            self.ports.start
        }

        fn second_block(&self) -> u16 {
            self.ports.start + BLOCK_SIZE
        }

        fn reserve(&self) -> HostPorts {
            HostPorts::reserve_in(self.ports.clone(), 0).expect("one of the two blocks is free")
        }
    }

    #[rstest]
    #[case::signalling(1)]
    #[case::ice_over_tcp(2)]
    fn a_block_with_a_port_that_another_program_listens_on_is_skipped(
        #[case] taken: u16,
        #[values(Ipv4Addr::UNSPECIFIED, Ipv4Addr::LOCALHOST)] address: Ipv4Addr,
    ) {
        // Given
        let blocks = TwoFreeBlocks::hold();
        let _service = TcpListener::bind((address, blocks.first_block() + taken)).expect("listen");

        // When
        let ports = blocks.reserve();

        // Then
        assert_eq!(ports.ws, blocks.second_block() + 1);
    }

    #[test]
    fn a_block_with_a_udp_port_in_use_is_skipped() {
        // Given
        let blocks = TwoFreeBlocks::hold();
        let _service =
            UdpSocket::bind((Ipv4Addr::UNSPECIFIED, blocks.first_block() + 3)).expect("bind");

        // When
        let ports = blocks.reserve();

        // Then
        assert_eq!(ports.ws, blocks.second_block() + 1);
    }

    #[test]
    fn a_dropped_claim_frees_its_block() {
        // Given
        let blocks = TwoFreeBlocks::hold();
        drop(blocks.reserve());

        // When
        let again = blocks.reserve();

        // Then
        assert_eq!(again.ws, blocks.first_block() + 1);
    }

    #[test]
    fn the_ports_stop_where_the_host_starts_to_hand_them_out() {
        assert_eq!(testkit_ports_below(32_768).unwrap(), 10_000..20_000);
        assert_eq!(testkit_ports_below(15_000).unwrap(), 10_000..15_000);
    }

    #[test]
    fn a_host_that_hands_out_all_ports_is_an_error_that_names_where_it_starts() {
        let refusal = testkit_ports_below(1_024)
            .expect_err("no port is left")
            .to_string();

        assert!(refusal.contains("hands out ports from 1024"), "{refusal}");
    }

    #[rstest]
    #[case::linux("32768\t60999\n", 32_768)]
    #[case::macos("49152\n65535\n", 49_152)]
    fn the_first_port_is_read_from_what_the_host_says(#[case] range: &str, #[case] first: u16) {
        assert_eq!(first_port_of(range).unwrap(), first);
    }

    #[rstest]
    #[case::nothing("")]
    #[case::one_number("32768")]
    #[case::no_numbers("unknown range")]
    fn a_range_that_cannot_be_read_is_an_error(#[case] range: &str) {
        assert!(first_port_of(range).is_err());
    }
}
