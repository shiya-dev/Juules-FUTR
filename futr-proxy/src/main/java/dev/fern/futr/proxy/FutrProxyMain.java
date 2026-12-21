package dev.fern.futr.proxy;

import java.net.InetAddress;

public final class FutrProxyMain {
    private FutrProxyMain() {}

    public static void main(String[] args) throws Exception {
        String host = "127.0.0.1";
        int port = FutrProxyServer.DEFAULT_PORT;
        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--host" -> { if (++i >= args.length) throw new IllegalArgumentException("--host requires a value"); host = args[i]; }
                case "--port" -> { if (++i >= args.length) throw new IllegalArgumentException("--port requires a value"); port = Integer.parseInt(args[i]); }
                case "--help" -> {
                    System.out.println("Usage: futr-proxy [--host 127.0.0.1] [--port 18765]");
                    return;
                }
                default -> throw new IllegalArgumentException("Unknown argument: " + args[i]);
            }
        }
        InetAddress address = InetAddress.getByName(host);
        if (!address.isLoopbackAddress() && !"true".equalsIgnoreCase(System.getenv("FUTR_ALLOW_REMOTE"))) {
            throw new IllegalArgumentException("Remote binding is disabled. Set FUTR_ALLOW_REMOTE=true only behind a trusted network boundary.");
        }
        try (FutrProxyServer server = new FutrProxyServer(address, port)) { server.serve(); }
    }
}
