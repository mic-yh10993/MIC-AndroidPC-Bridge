package org.mic.androidpc.ime;

import android.inputmethodservice.InputMethodService;
import android.os.Bundle;
import android.view.KeyEvent;
import android.view.inputmethod.InputConnection;
import android.net.LocalServerSocket;
import android.net.LocalSocket;
import android.net.LocalSocketAddress;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Minimal ROM-side endpoint for the MIC-AndroidPC-Bridge JSON-lines IME protocol.
 * The host-side transport is intentionally separate from Android InputConnection.
 */
public final class MicAndroidPCInputMethodService extends InputMethodService {
    private static final String SOCKET_NAME = "mic-androidpc-bridge-ime";
    private final ExecutorService executor = Executors.newSingleThreadExecutor();
    private volatile boolean running;
    private LocalServerSocket server;

    @Override
    public void onCreate() {
        super.onCreate();
        running = true;
        executor.execute(this::serve);
    }

    @Override
    public void onDestroy() {
        running = false;
        closeServer();
        executor.shutdownNow();
        super.onDestroy();
    }

    private void serve() {
        try {
            server = new LocalServerSocket(new LocalSocketAddress(
                    SOCKET_NAME, LocalSocketAddress.Namespace.ABSTRACT));
            while (running) {
                try (LocalSocket client = server.accept()) {
                    BufferedReader reader = new BufferedReader(
                            new InputStreamReader(client.getInputStream(), "UTF-8"));
                    String line;
                    while (running && (line = reader.readLine()) != null) {
                        handle(line);
                    }
                } catch (IOException ignored) {
                    if (running) {
                        // The next connection is accepted after a client disconnects.
                    }
                }
            }
        } catch (IOException ignored) {
            // The system log will show service startup failure; avoid killing system_server.
        }
    }

    private void handle(String line) {
        try {
            JSONObject envelope = new JSONObject(line);
            if (envelope.optInt("version", -1) != 1) return;
            String kind = envelope.optString("kind", "");
            JSONObject payload = envelope.optJSONObject("payload");
            if (payload == null) return;
            InputConnection connection = getCurrentInputConnection();
            if (connection == null) return;

            if ("commit_text".equals(kind)) {
                String text = payload.optString("text", "");
                if (!text.isEmpty()) connection.commitText(text, 1);
            } else if ("key_event".equals(kind)) {
                sendKeyEvent(connection, payload);
            }
        } catch (Exception ignored) {
            // Malformed host messages must not terminate the IME process.
        }
    }

    private void sendKeyEvent(InputConnection connection, JSONObject payload) {
        String keyName = payload.optString("key", "");
        int keyCode = KeyEvent.keyCodeFromString("KEYCODE_" + keyName.toUpperCase());
        if (keyCode == KeyEvent.KEYCODE_UNKNOWN) return;
        boolean pressed = payload.optBoolean("pressed", false);
        int action = pressed ? KeyEvent.ACTION_DOWN : KeyEvent.ACTION_UP;
        connection.sendKeyEvent(new KeyEvent(action, keyCode));
    }

    private void closeServer() {
        if (server != null) {
            try {
                server.close();
            } catch (IOException ignored) {
                // Best effort during service shutdown.
            }
            server = null;
        }
    }
}
