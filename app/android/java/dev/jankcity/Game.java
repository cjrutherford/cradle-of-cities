package dev.jankcity;

import android.app.NativeActivity;
import android.content.ContentResolver;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

/**
 * Receives the files that a player picks or that other apps hand over, which a
 * native activity cannot do by itself. Everything else is in app/src/android.rs.
 */
public final class Game extends NativeActivity {
    private static final int PICKED = 1;
    private Uri file;
    private static final int LOAD_TOWN = 2, SAVE_TOWN = 3;
    private Uri town;
    private byte[] export;

    public synchronized Uri takeTown() {
        Uri result = town;
        town = null;
        return result;
    }

    private void notice(String text) {
        runOnUiThread(() -> android.widget.Toast.makeText(this, text, android.widget.Toast.LENGTH_LONG).show());
    }

    public void transferTown(byte[] bytes) {
        runOnUiThread(() -> {
            boolean save = bytes != null;
            export = bytes;
            Intent intent = new Intent(save ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE).setType(save ? "application/octet-stream" : "*/*");
            if (save) intent.putExtra(Intent.EXTRA_TITLE, "Cradle.town");
            try {
                startActivityForResult(intent, save ? SAVE_TOWN : LOAD_TOWN);
            } catch (android.content.ActivityNotFoundException e) {
                export = null;
                notice("No file picker is available.");
            }
        });
    }

    @Override
    protected void onCreate(Bundle before) {
        super.onCreate(before);
        // From the list of recent apps, the same file comes again.
        boolean again = (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
        if (before == null && !again) {
            offer(getIntent());
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        // NativeActivity finishes when the Rust event loop exits. Both winit and
        // Bevy keep process-wide state that cannot be reused by a new Activity.
        // Leave backgrounding, screen lock and configuration changes alone.
        if (isFinishing() && !isChangingConfigurations()) {
            android.os.Process.killProcess(android.os.Process.myPid());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        offer(intent);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent answer) {
        super.onActivityResult(request, result, answer);
        if (request == SAVE_TOWN || request == LOAD_TOWN) {
            byte[] bytes = export;
            export = null;
            if (result != RESULT_OK || answer == null) return;
            Uri uri = answer.getData();
            if (uri == null || !ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())) return;
            if (request == LOAD_TOWN) {
                synchronized (this) { town = uri; }
            } else if (bytes != null) {
                new Thread(() -> {
                    try (java.io.OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                        if (out == null) throw new IOException();
                        out.write(bytes);
                    } catch (IOException | RuntimeException error) {
                        notice("Could not export this town.");
                        return;
                    }
                    notice("Town exported.");
                }).start();
            } else {
                notice("Please export the town again.");
            }
            return;
        }
        if (request == PICKED && result == RESULT_OK && answer != null) {
            hold(answer.getData());
        }
    }

    @SuppressWarnings("deprecation") // The new way needs a newer Android.
    private void offer(Intent intent) {
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            hold(intent.getData());
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            hold((Uri) intent.getParcelableExtra(Intent.EXTRA_STREAM));
        }
    }

    /** Only what another app shares; a plain path could point at our own files. */
    private synchronized void hold(Uri uri) {
        if (uri != null && ContentResolver.SCHEME_CONTENT.equals(uri.getScheme())) {
            file = uri;
        }
    }

    /** Lets the player pick a file. */
    public void pick() {
        // No kind of file is registered for .city, so all are on show.
        Intent ask = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        ask.addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
        runOnUiThread(() -> {
            try {
                startActivityForResult(ask, PICKED);
            } catch (android.content.ActivityNotFoundException none) {
                android.util.Log.e("JankCity", "nothing here can pick files", none);
            }
        });
    }

    /** Shows a page of the web in the browser. */
    public void show(String page) {
        Intent ask = new Intent(Intent.ACTION_VIEW, Uri.parse(page));
        runOnUiThread(() -> {
            try {
                startActivity(ask);
            } catch (android.content.ActivityNotFoundException none) {
                android.util.Log.e("JankCity", "nothing here can show pages", none);
            }
        });
    }

    /** The file waiting to be read, once. */
    public synchronized Uri take() {
        Uri taken = file;
        file = null;
        return taken;
    }

    /** Reads at most one byte more than `most`, which tells that it is too large. */
    public byte[] read(Uri uri, int most) throws IOException {
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            if (in == null) {
                throw new IOException("nothing to read");
            }
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] part = new byte[1 << 16];
            int n;
            while (all.size() <= most
                    && (n = in.read(part, 0, Math.min(part.length, most + 1 - all.size()))) > 0) {
                all.write(part, 0, n);
            }
            return all.toByteArray();
        }
    }
}
