package org.example.network;

import static android.system.OsConstants.*;

import android.app.Activity;
import android.net.ConnectivityManager;
import android.net.LocalServerSocket;
import android.net.LocalSocket;
import android.net.LocalSocketAddress;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.system.ErrnoException;
import android.system.Os;
import android.system.StructPollfd;
import android.system.StructTimeval;
import android.util.Log;
import android.widget.TextView;
import java.io.FileDescriptor;
import java.io.IOException;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.channels.SelectionKey;
import java.nio.channels.Selector;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * The network as an app meets it. It reaches example.com and a public name
 * server, and sends nothing but the requests below. The addresses that a
 * device has differ, so no answer holds one.
 */
public final class ProbeActivity extends Activity {
    private static final String HOST = "example.com";
    /** TEST-NET-1. Nobody answers there. */
    private static final String NOBODY = "192.0.2.1";
    private static final InetAddress V4 = place(127, 0, 0, 1);
    private static final byte[] NAME_SERVER = {8, 8, 8, 8};
    private static final byte[] ASK =
            ("HEAD / HTTP/1.1\r\nHost: " + HOST + "\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII);
    private String phase;
    private InetAddress host;

    private interface Step {
        Object run() throws Exception;
    }

    private interface Use {
        Object with(FileDescriptor socket) throws Exception;
    }

    private void step(String name, Step step) {
        String result;
        try {
            result = String.valueOf(step.run());
        } catch (ErrnoException error) {
            result = said(error.errno);
        } catch (Throwable error) {
            Log.w("NetworkProbeDetail", name, error);
            Throwable cause = error.getCause();
            result = error.getClass().getName()
                    + (cause instanceof ErrnoException ? ":" + said(((ErrnoException) cause).errno) : "");
        }
        Log.i("NetworkProbe", phase + "." + name + "=" + result);
    }

    private static InetAddress place(int... bytes) {
        try {
            return InetAddress.getByAddress(new byte[] {(byte) bytes[0], (byte) bytes[1], (byte) bytes[2], (byte) bytes[3]});
        } catch (IOException error) {
            throw new AssertionError(error);
        }
    }

    /** OsConstants does not name them all. */
    private static String said(int errno) {
        String name = errnoName(errno);
        return name != null ? name : "errno " + errno;
    }

    private void socket(String name, int family, int type, Use use) {
        step(name, () -> {
            FileDescriptor socket = Os.socket(family, type, 0);
            try {
                return use.with(socket);
            } finally {
                Os.close(socket);
            }
        });
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView view = new TextView(this);
        view.setText("Network Probe");
        setContentView(view);
        phase = getPackageName().endsWith("offline") ? "offline" : "online";
        new Thread(() -> {
            if (phase.equals("offline")) offline(); else online();
            Log.i("NetworkProbe", phase + ".end=done");
        }, "network").start();
    }

    private void offline() {
        step("socket_tcp", () -> Os.socket(AF_INET, SOCK_STREAM, 0) != null);
        step("socket_udp", () -> Os.socket(AF_INET, SOCK_DGRAM, 0) != null);
        step("socket_tcp6", () -> Os.socket(AF_INET6, SOCK_STREAM, 0) != null);
        step("socket_unix", () -> Os.socket(AF_UNIX, SOCK_STREAM, 0) != null);
        step("name", () -> InetAddress.getByName(HOST) != null);
        step("numeric", () -> InetAddress.getByName("192.0.2.1"));
        step("connect", () -> {
            new Socket().connect(new InetSocketAddress(InetAddress.getByAddress(NAME_SERVER), 53), 3000);
            return "connected";
        });
        step("manager", () -> getSystemService(ConnectivityManager.class).getActiveNetwork());
    }

    private void online() {
        names();
        idle();
        local();
        tcp();
        udp();
        library();
        manager();
    }

    private void names() {
        step("name", () -> {
            for (InetAddress address : InetAddress.getAllByName(HOST)) {
                if (address instanceof Inet4Address) host = address;
            }
            return host.getHostName();
        });
        step("name_absent", () -> InetAddress.getByName("nobody.invalid"));
        step("name_empty", () -> InetAddress.getByName("").isLoopbackAddress());
        step("name_local", () -> InetAddress.getByName("localhost").isLoopbackAddress());
        step("name_numeric", () -> InetAddress.getByName("2001:db8::1"));
        step("name_text", () -> InetAddress.getByName("a b"));
    }

    /** What a socket says before it is connected. */
    private void idle() {
        for (int family : new int[] {AF_INET, AF_INET6}) {
            String f = family == AF_INET ? "4" : "6";
            socket("idle_name" + f, family, SOCK_STREAM, s -> {
                InetSocketAddress name = (InetSocketAddress) Os.getsockname(s);
                return name.getAddress().isAnyLocalAddress() + ":" + name.getPort();
            });
            socket("idle_peer" + f, family, SOCK_STREAM, Os::getpeername);
        }
        socket("idle_read", AF_INET, SOCK_STREAM, s -> Os.read(s, new byte[1], 0, 1));
        socket("idle_recv", AF_INET, SOCK_STREAM, s -> Os.recvfrom(s, new byte[1], 0, 1, 0, null));
        socket("idle_shutdown", AF_INET, SOCK_STREAM, s -> {
            Os.shutdown(s, SHUT_RDWR);
            return "done";
        });
        socket("idle_poll", AF_INET, SOCK_STREAM, s -> poll(s, POLLIN | POLLOUT, 0));
        socket("idle_poll_udp", AF_INET, SOCK_DGRAM, s -> poll(s, POLLIN | POLLOUT, 0));
        socket("idle_send_udp", AF_INET, SOCK_DGRAM, s -> Os.write(s, new byte[1], 0, 1));
        // AF_X25, PACKET, BLUETOOTH, ALG, VSOCK, one that never was, and one too large.
        for (int family : new int[] {9, 17, 31, 38, 40, 45, 77, -1}) {
            step("socket_family" + family, () -> Os.socket(family, SOCK_STREAM, 0) != null);
        }
        step("socket_order", () -> Os.socket(77, 77, 0));
        step("socket_order_type", () -> Os.socket(77, 15, 0));
        step("socket_type_large", () -> Os.socket(AF_INET, 15, 0));
        step("socket_type_none", () -> Os.socket(AF_INET, 0, 0));
        step("socket_type_rdm", () -> Os.socket(AF_INET, 4, 0));
        step("socket_protocol_large", () -> Os.socket(AF_INET, SOCK_STREAM, 9999));
        step("socket_protocol_negative", () -> Os.socket(AF_INET, SOCK_STREAM, -1));
        step("socket_ping", () -> Os.socket(AF_INET, SOCK_DGRAM, IPPROTO_ICMP) != null);
        // NETLINK_ROUTE, a reserved one, SOCK_DIAG, KOBJECT_UEVENT, GENERIC, and one too large.
        for (int protocol : new int[] {0, 2, 4, 15, 16, 99}) {
            step("netlink" + protocol, () -> Os.socket(AF_NETLINK, SOCK_DGRAM, protocol) != null);
        }
        step("netlink_stream", () -> Os.socket(AF_NETLINK, SOCK_STREAM, 0) != null);
        step("unix_stream", () -> Os.socket(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0) != null);
        step("unix_datagram", () -> Os.socket(AF_UNIX, SOCK_DGRAM, 0) != null);
        step("unix_packet", () -> Os.socket(AF_UNIX, SOCK_SEQPACKET, 0) != null);
        step("unix_raw", () -> Os.socket(AF_UNIX, SOCK_RAW, 0) != null);
        step("unix_rdm", () -> Os.socket(AF_UNIX, 4, 0) != null);
        step("unix_protocol", () -> Os.socket(AF_UNIX, SOCK_STREAM, 1) != null);
        step("unix_protocol_large", () -> Os.socket(AF_UNIX, SOCK_STREAM, 9) != null);
        step("socket_type", () -> Os.socket(AF_INET, 77, 0));
        step("socket_protocol", () -> Os.socket(AF_INET, SOCK_STREAM, IPPROTO_UDP));
        step("socket_raw", () -> Os.socket(AF_INET, SOCK_RAW, IPPROTO_ICMP));
        socket("option_absent", AF_INET, SOCK_STREAM, s -> {
            Os.setsockoptInt(s, SOL_SOCKET, 9999, 1);
            return "set";
        });
        socket("option_v6only", AF_INET6, SOCK_STREAM, s -> {
            Os.setsockoptInt(s, IPPROTO_IPV6, IPV6_V6ONLY, 1);
            return "set";
        });
        socket("option_ttl", AF_INET, SOCK_STREAM, s -> {
            Os.setsockoptInt(s, IPPROTO_IP, IP_TTL, 33);
            return "set";
        });
        step("option_stream", () -> {
            try (Socket s = new Socket()) {
                String before = options(s);
                s.setTcpNoDelay(true);
                s.setKeepAlive(true);
                s.setReuseAddress(true);
                s.setTrafficClass(16);
                s.setSoLinger(true, 3);
                s.setReceiveBufferSize(65536);
                return before + ">" + options(s) + ":" + s.getReceiveBufferSize();
            }
        });
        step("option_datagram", () -> {
            try (DatagramSocket s = new DatagramSocket()) {
                boolean before = s.getBroadcast();
                s.setBroadcast(false);
                return before + ">" + s.getBroadcast() + ":" + s.isBound();
            }
        });
    }

    private static String options(Socket s) throws IOException {
        return s.getTcpNoDelay() + "," + s.getKeepAlive() + "," + s.getReuseAddress() + ","
                + s.getTrafficClass() + "," + s.getSoLinger();
    }

    private void local() {
        step("local_absent", () -> connected(new LocalSocketAddress("aether.nobody")));
        step("local_file_absent", () -> connected(new LocalSocketAddress(
                getFilesDir() + "/nobody", LocalSocketAddress.Namespace.FILESYSTEM)));
        step("local_reserved_absent", () -> connected(new LocalSocketAddress(
                "nobody", LocalSocketAddress.Namespace.RESERVED)));
        step("local_server", () -> {
            try (LocalServerSocket server = new LocalServerSocket("org.example.network.local");
                    LocalSocket client = new LocalSocket()) {
                client.connect(server.getLocalSocketAddress());
                try (LocalSocket taken = server.accept()) {
                    client.getOutputStream().write(7);
                    return taken.getInputStream().read();
                }
            }
        });
        step("interfaces", () -> {
            boolean loopback = false;
            boolean other = false;
            for (NetworkInterface found : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                if (found.isLoopback()) loopback = found.isUp();
                else if (found.isUp() && !found.getInterfaceAddresses().isEmpty()) other = true;
            }
            return loopback + ":" + other;
        });
        step("interface_name", () -> NetworkInterface.getByName("lo").getInetAddresses().hasMoreElements());
        step("interface_absent", () -> NetworkInterface.getByName("nobody0"));
        step("reachable", () -> InetAddress.getByName(NOBODY).isReachable(500));
    }

    private static String connected(LocalSocketAddress address) throws IOException {
        try (LocalSocket socket = new LocalSocket()) {
            socket.connect(address);
            return "connected";
        } catch (IOException error) {
            return error.getMessage();
        }
    }

    private void tcp() {
        socket("tcp", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.write(s, ASK, 0, ASK.length);
            return until(s);
        });
        socket("tcp_mapped", AF_INET6, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.write(s, ASK, 0, ASK.length);
            return until(s);
        });
        socket("tcp_names", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            InetSocketAddress own = (InetSocketAddress) Os.getsockname(s);
            InetSocketAddress peer = (InetSocketAddress) Os.getpeername(s);
            return !own.getAddress().isAnyLocalAddress() + ":" + (own.getPort() > 1023) + ":"
                    + peer.getAddress().equals(host) + ":" + peer.getPort();
        });
        socket("tcp_again", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.connect(s, host, 80);
            return "connected twice";
        });
        socket("tcp_half", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.write(s, ASK, 0, ASK.length);
            Os.shutdown(s, SHUT_WR);
            return until(s);
        });
        socket("tcp_pipe", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.shutdown(s, SHUT_WR);
            return Os.sendto(s, ASK, 0, ASK.length, 0, null, 0);
        });
        socket("tcp_shut", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.shutdown(s, SHUT_RD);
            return Os.read(s, new byte[1], 0, 1);
        });
        socket("tcp_timeout", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.setsockoptTimeval(s, SOL_SOCKET, SO_RCVTIMEO, StructTimeval.fromMillis(300));
            return Os.read(s, new byte[1], 0, 1);
        });
        socket("tcp_peek", AF_INET, SOCK_STREAM, s -> {
            Os.connect(s, host, 80);
            Os.write(s, ASK, 0, ASK.length);
            byte[] seen = new byte[4];
            Os.recvfrom(s, seen, 0, 4, MSG_PEEK, null);
            byte[] read = new byte[4];
            Os.read(s, read, 0, 4);
            return ascii(seen, 4) + ":" + ascii(read, 4);
        });
        socket("async", AF_INET, SOCK_STREAM, s -> {
            Os.fcntlInt(s, F_SETFL, O_NONBLOCK);
            String first;
            try {
                Os.connect(s, host, 80);
                first = "connected";
            } catch (ErrnoException error) {
                first = said(error.errno);
            }
            String events = poll(s, POLLOUT, 8000);
            String empty;
            try {
                empty = "" + Os.read(s, new byte[1], 0, 1);
            } catch (ErrnoException none) {
                empty = said(none.errno);
            }
            Os.write(s, ASK, 0, ASK.length);
            return first + ":" + events + ":" + empty + ":" + poll(s, POLLIN, 8000);
        });
        socket("async_pending", AF_INET, SOCK_STREAM, s -> {
            Os.fcntlInt(s, F_SETFL, O_NONBLOCK);
            InetAddress nobody = InetAddress.getByName(NOBODY);
            try {
                Os.connect(s, nobody, 80);
            } catch (ErrnoException first) {
                try {
                    Os.connect(s, nobody, 80);
                } catch (ErrnoException second) {
                    return said(first.errno) + ":" + said(second.errno) + ":" + poll(s, POLLOUT, 300);
                }
            }
            return "connected";
        });
        // What a channel does to a socket before it closes it.
        step("replaced", () -> {
            FileDescriptor one = new FileDescriptor();
            FileDescriptor other = new FileDescriptor();
            Os.socketpair(AF_UNIX, SOCK_STREAM, 0, one, other);
            Os.close(other);
            try (ParcelFileDescriptor held = ParcelFileDescriptor.dup(Os.socket(AF_INET, SOCK_STREAM, 0))) {
                Os.connect(held.getFileDescriptor(), host, 80);
                Os.dup2(one, held.getFd());
                return Os.read(held.getFileDescriptor(), new byte[1], 0, 1);
            } finally {
                Os.close(one);
            }
        });
        step("closed_elsewhere", () -> {
            FileDescriptor s = Os.socket(AF_INET, SOCK_STREAM, 0);
            Os.connect(s, host, 80);
            Socket held = new Socket();
            held.connect(new InetSocketAddress(host, 80), 8000);
            new Thread(() -> {
                try {
                    Thread.sleep(300);
                    held.close();
                } catch (InterruptedException | IOException ignored) {
                }
            }).start();
            try {
                return held.getInputStream().read();
            } finally {
                Os.close(s);
            }
        });
    }

    private void udp() {
        InetAddress server;
        try {
            server = InetAddress.getByAddress(NAME_SERVER);
        } catch (IOException error) {
            throw new AssertionError(error);
        }
        byte[] question = question();
        socket("udp", AF_INET, SOCK_DGRAM, s -> {
            Os.setsockoptTimeval(s, SOL_SOCKET, SO_RCVTIMEO, StructTimeval.fromMillis(8000));
            Os.connect(s, server, 53);
            Os.write(s, question, 0, question.length);
            byte[] answer = new byte[512];
            return Os.read(s, answer, 0, 512) > question.length && answer[1] == question[1];
        });
        socket("udp_from", AF_INET, SOCK_DGRAM, s -> {
            Os.setsockoptTimeval(s, SOL_SOCKET, SO_RCVTIMEO, StructTimeval.fromMillis(8000));
            Os.sendto(s, question, 0, question.length, 0, server, 53);
            InetSocketAddress from = new InetSocketAddress(0);
            byte[] answer = new byte[512];
            int length = Os.recvfrom(s, answer, 0, 512, 0, from);
            return (length > question.length) + ":" + from.getAddress().equals(server) + ":" + from.getPort();
        });
        socket("udp_short", AF_INET, SOCK_DGRAM, s -> {
            Os.setsockoptTimeval(s, SOL_SOCKET, SO_RCVTIMEO, StructTimeval.fromMillis(8000));
            Os.connect(s, server, 53);
            Os.write(s, question, 0, question.length);
            int read = Os.read(s, new byte[4], 0, 4);
            Os.setsockoptTimeval(s, SOL_SOCKET, SO_RCVTIMEO, StructTimeval.fromMillis(300));
            // The rest of a datagram is gone.
            try {
                return read + ":" + Os.read(s, new byte[4], 0, 4);
            } catch (ErrnoException gone) {
                return read + ":" + said(gone.errno);
            }
        });
        socket("udp_bind", AF_INET, SOCK_DGRAM, s -> {
            Os.bind(s, InetAddress.getByName("0.0.0.0"), 0);
            return ((InetSocketAddress) Os.getsockname(s)).getPort() > 0;
        });
        step("udp_java", () -> {
            try (DatagramSocket s = new DatagramSocket()) {
                s.setSoTimeout(8000);
                s.send(new DatagramPacket(question, question.length, server, 53));
                DatagramPacket answer = new DatagramPacket(new byte[512], 512);
                s.receive(answer);
                return answer.getAddress().equals(server) + ":" + answer.getPort();
            }
        });
    }

    private void library() {
        step("java_timeout", () -> {
            try (Socket s = new Socket()) {
                s.connect(new InetSocketAddress(NOBODY, 80), 1000);
                return "connected";
            }
        });
        step("java_nio", () -> {
            try (SocketChannel channel = SocketChannel.open(); Selector selector = Selector.open()) {
                channel.configureBlocking(false);
                channel.connect(new InetSocketAddress(host, 80));
                channel.register(selector, SelectionKey.OP_CONNECT);
                int ready = selector.select(8000);
                boolean connected = channel.finishConnect();
                channel.keyFor(selector).interestOps(SelectionKey.OP_READ);
                channel.write(ByteBuffer.wrap(ASK));
                selector.selectedKeys().clear();
                ready += selector.select(8000);
                ByteBuffer read = ByteBuffer.allocate(4);
                channel.read(read);
                return connected + ":" + ready + ":" + ascii(read.array(), 4);
            }
        });
        step("http", () -> code("http://" + HOST + "/"));
        step("https", () -> code("https://" + HOST + "/"));
        step("https_wrong", () -> code("https://wrong.host.badssl.com/"));
        step("https_expired", () -> code("https://expired.badssl.com/"));
        for (InetAddress place : new InetAddress[] {InetAddress.getLoopbackAddress(), V4, null}) {
            String name = place == null ? "_any" : place == V4 ? "_v4" : "";
            step("server" + name, () -> served(place));
        }
        step("server_family", () -> InetAddress.getLoopbackAddress() instanceof Inet4Address);
        step("server_names", () -> {
            try (ServerSocket server = new ServerSocket(0, 1, V4);
                    Socket client = new Socket(V4, server.getLocalPort());
                    Socket taken = server.accept()) {
                return client.getPort() == server.getLocalPort()
                        && taken.getLocalPort() == server.getLocalPort()
                        && taken.getPort() == client.getLocalPort() && taken.getInetAddress().equals(V4)
                        && client.getInetAddress().equals(V4) && client.getLocalAddress().equals(V4);
            }
        });
        step("server_taken", () -> {
            try (ServerSocket server = new ServerSocket(0, 1, V4);
                    ServerSocket second = new ServerSocket(server.getLocalPort(), 1, V4)) {
                return second.isBound();
            }
        });
        step("server_again", () -> {
            int port;
            try (ServerSocket server = new ServerSocket(0, 1, V4)) {
                port = server.getLocalPort();
            }
            try (ServerSocket server = new ServerSocket(port, 1, V4)) {
                return server.getLocalPort() == port;
            }
        });
        step("server_low", () -> new ServerSocket(80, 1, V4));
        step("server_elsewhere", () -> new ServerSocket(0, 1, InetAddress.getByName(NOBODY)));
        step("server_timeout", () -> {
            try (ServerSocket server = new ServerSocket(0, 1, V4)) {
                server.setSoTimeout(200);
                return server.accept();
            }
        });
        step("server_closed", () -> {
            ServerSocket server = new ServerSocket(0, 1, V4);
            new Thread(() -> {
                try {
                    Thread.sleep(300);
                    server.close();
                } catch (InterruptedException | IOException ignored) {
                }
            }).start();
            return server.accept();
        });
        step("server_absent", () -> {
            int port;
            try (ServerSocket server = new ServerSocket(0, 1, V4)) {
                port = server.getLocalPort();
            }
            return new Socket(V4, port).isConnected();
        });
        step("server_nio", () -> {
            try (ServerSocketChannel server = ServerSocketChannel.open(); Selector selector = Selector.open()) {
                server.bind(new InetSocketAddress(V4, 0)).configureBlocking(false);
                String empty = String.valueOf(server.accept());
                server.register(selector, SelectionKey.OP_ACCEPT);
                int before = selector.selectNow();
                try (SocketChannel client = SocketChannel.open(server.getLocalAddress())) {
                    int after = selector.select(8000);
                    try (SocketChannel taken = server.accept()) {
                        client.write(ByteBuffer.wrap(new byte[100000]));
                        ByteBuffer read = ByteBuffer.allocate(100000);
                        while (read.hasRemaining() && taken.read(read) >= 0) continue;
                        client.shutdownOutput();
                        return empty + ":" + before + ":" + after + ":" + read.position() + ":" + taken.read(ByteBuffer.allocate(1));
                    }
                }
            }
        });
    }

    /** An answer from this very process. */
    private static int served(InetAddress place) throws IOException {
        try (ServerSocket server = new ServerSocket(0, 1, place);
                Socket client = new Socket(place == null ? V4 : place, server.getLocalPort());
                Socket taken = server.accept()) {
            client.getOutputStream().write(7);
            return taken.getInputStream().read();
        }
    }

    private void manager() {
        ConnectivityManager manager = getSystemService(ConnectivityManager.class);
        Network network = manager.getActiveNetwork();
        step("active", () -> network != null);
        step("capabilities", () -> {
            NetworkCapabilities have = manager.getNetworkCapabilities(network);
            return have.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) + ":"
                    + have.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) + ":"
                    + have.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN) + ":"
                    + have.hasCapability(NetworkCapabilities.NET_CAPABILITY_MMS);
        });
        step("link", () -> !manager.getLinkProperties(network).getDnsServers().isEmpty());
        step("bound", () -> manager.getBoundNetworkForProcess());
        step("bind_socket", () -> {
            try (Socket s = network.getSocketFactory().createSocket()) {
                s.connect(new InetSocketAddress(host, 80), 8000);
                return s.isConnected();
            }
        });
        step("network_name", () -> network.getByName(HOST) != null);
        step("callback", () -> {
            CountDownLatch available = new CountDownLatch(1);
            ConnectivityManager.NetworkCallback callback = new ConnectivityManager.NetworkCallback() {
                @Override
                public void onAvailable(Network found) {
                    if (found.equals(network)) available.countDown();
                }
            };
            manager.registerDefaultNetworkCallback(callback);
            boolean heard = available.await(8, TimeUnit.SECONDS);
            manager.unregisterNetworkCallback(callback);
            return heard;
        });
        step("callback_again", () -> {
            manager.unregisterNetworkCallback(new ConnectivityManager.NetworkCallback());
            return "done";
        });
        step("callback_request", () -> {
            CountDownLatch lost = new CountDownLatch(1);
            NetworkRequest request = new NetworkRequest.Builder()
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build();
            ConnectivityManager.NetworkCallback callback = new ConnectivityManager.NetworkCallback() {
                @Override
                public void onCapabilitiesChanged(Network found, NetworkCapabilities have) {
                    lost.countDown();
                }
            };
            manager.registerNetworkCallback(request, callback);
            boolean heard = lost.await(8, TimeUnit.SECONDS);
            manager.unregisterNetworkCallback(callback);
            return heard;
        });
    }

    /** The first word of the answer, and that the other side closed. */
    private static String until(FileDescriptor socket) throws ErrnoException, IOException {
        byte[] all = new byte[65536];
        int length = 0;
        int read;
        while ((read = Os.read(socket, all, length, all.length - length)) > 0) length += read;
        return ascii(all, Math.min(length, 4)) + ":" + read;
    }

    private static String ascii(byte[] bytes, int length) {
        return new String(bytes, 0, length, StandardCharsets.US_ASCII);
    }

    private static String poll(FileDescriptor socket, int events, int patience) throws ErrnoException {
        StructPollfd asked = new StructPollfd();
        asked.fd = socket;
        asked.events = (short) events;
        int ready = Os.poll(new StructPollfd[] {asked}, patience);
        return ready + "/" + Integer.toHexString(asked.revents & 0xffff);
    }

    private static int code(String url) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(8000);
        connection.setReadTimeout(8000);
        try {
            connection.getInputStream().close();
            return connection.getResponseCode();
        } finally {
            connection.disconnect();
        }
    }

    /** A for example.com, as RFC 1035 has it. */
    private static byte[] question() {
        ByteBuffer out = ByteBuffer.allocate(64);
        out.putShort((short) 0x1234).putShort((short) 0x0100).putShort((short) 1);
        out.putShort((short) 0).putInt(0);
        for (String label : HOST.split("\\.")) {
            out.put((byte) label.length()).put(label.getBytes(StandardCharsets.US_ASCII));
        }
        out.put((byte) 0).putShort((short) 1).putShort((short) 1);
        byte[] bytes = new byte[out.position()];
        out.flip();
        out.get(bytes);
        return bytes;
    }
}
