//! The network of an app, as netd gives it to one uid on a device. The app
//! process has no network. It asks for each connection over a private
//! channel, and gets back a socket that reaches only that destination.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "the supervisor of installed apps needs the keystore"
    )
)]

mod resolver;
mod server;
mod wire;

#[cfg(any(test, feature = "keystore"))]
pub(crate) use server::serve;
pub(crate) use wire::{Network, Wanted};

#[cfg(test)]
use {
    crate::platforms::inet,
    server::{ECONNREFUSED, ENETUNREACH, serve_where},
    std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
    },
    wire::REQUEST,
};

/// A network of this Mac, for the tests of the guest side.
#[cfg(test)]
pub(crate) fn local() -> Network {
    let (app, own) = UnixStream::pair().unwrap();
    serve_where(own, |_| None).unwrap();
    Network::new(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> Network {
        let (app, own) = UnixStream::pair().unwrap();
        serve(own).unwrap();
        Network::new(app)
    }

    #[test]
    fn a_request_survives_the_channel_and_ipv4_has_one_form() {
        for wanted in [
            Wanted::Stream("192.0.2.7:443".parse().unwrap()),
            Wanted::Datagram("[2001:db8::5]:53".parse().unwrap()),
            Wanted::Stream("[fe80::1%7]:80".parse().unwrap()),
            Wanted::Resolver,
            Wanted::Addresses,
        ] {
            assert_eq!(Wanted::decode(&wanted.encode()).unwrap(), wanted);
        }
        let mapped = Wanted::Stream("[::ffff:127.0.0.1]:80".parse().unwrap());
        assert_eq!(
            Wanted::decode(&mapped.encode()).unwrap(),
            Wanted::Stream("127.0.0.1:80".parse().unwrap())
        );
        assert!(Wanted::decode(&[9; REQUEST]).is_err());
    }

    #[test]
    fn no_address_of_this_mac_is_reached() {
        // Something listens on every address of the Mac.
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let network = network();
        for host in ["127.0.0.1", "127.9.9.9", "0.0.0.0", "[::1]", "[::]"] {
            let to = format!("{host}:{port}").parse().unwrap();
            for wanted in [Wanted::Stream(to), Wanted::Datagram(to)] {
                assert_eq!(network.open(wanted).unwrap().unwrap_err(), ECONNREFUSED);
            }
        }
        let mapped = Wanted::Stream(format!("[::ffff:7f00:1]:{port}").parse().unwrap());
        assert_eq!(network.open(mapped).unwrap().unwrap_err(), ECONNREFUSED);
        for host in ["[::7f00:1]", "224.0.0.251", "255.255.255.255", "[ff02::1]"] {
            let to = Wanted::Datagram(format!("{host}:{port}").parse().unwrap());
            assert_eq!(network.open(to).unwrap().unwrap_err(), ENETUNREACH);
        }
        assert!(inet::is_own("127.0.0.1".parse().unwrap()).unwrap());
        assert!(!inet::is_own("192.0.2.1".parse().unwrap()).unwrap());
    }

    #[test]
    fn the_resolver_answers_in_the_form_of_bionic() {
        let network = network();
        let ask = |question: &[u8]| {
            let mut stream = UnixStream::from(network.open(Wanted::Resolver).unwrap().unwrap());
            stream.write_all(question).unwrap();
            let mut answer = Vec::new();
            stream.read_to_end(&mut answer).unwrap();
            answer
        };
        // A literal needs no network.
        let answer = ask(b"getaddrinfo 192.0.2.7 80 4 0 1 6 0\0");
        assert_eq!(&answer[..4], b"222\0");
        let ints: Vec<_> = (answer[4..28].chunks(4))
            .map(|word| i32::from_be_bytes(word.try_into().unwrap()))
            .collect();
        assert_eq!(ints, [1, 4, 2, 1, 6, 16]);
        assert_eq!(&answer[28..36], &[2, 0, 0, 80, 192, 0, 2, 7]);
        assert_eq!(&answer[44..], &[0; 8]);
        for refused in [
            &b"getaddrinfo nome.invalid ^ 0 0 1 0 0\0"[..],
            b"gethostbyaddr 192.0.2.7 4 2 0\0",
            b"getaddrinfo x\0",
            b"\xff\0",
        ] {
            assert_eq!(ask(refused), b"401\0\0\0\0\0");
        }
    }
}
