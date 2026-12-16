package com.servepeak.monkeystory;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

/**
 * Storage Access Framework bridge for the native shell.
 *
 * The game runs in a NativeActivity, which cannot receive
 * {@code startActivityForResult} results. This tiny activity does one
 * SAF operation (create-document for export, open-document for
 * import), moves the bytes through the app-private mailbox directory
 * the Rust shell polls, reports the outcome there, and finishes back
 * to the game. Access is scoped to exactly the URI the user picks —
 * no storage permission is requested or needed.
 *
 * Mailbox wire format (mirrors {@code parse_mailbox_result} in
 * crates/monkeystory-mobile/src/lib.rs):
 *   result.txt  first line: "ok export <name> <bytes>",
 *               "ok import <name> <bytes>", "cancel ...", or
 *               "pending ..." (pre-written by Rust before launch so a
 *               bridge that never runs cannot fake success)
 *   payload.bin the save bytes (export source / import copy)
 */
public class TransferBridgeActivity extends Activity {
    private static final int REQ_EXPORT = 4101;
    private static final int REQ_IMPORT = 4102;

    private String mode;
    private String mailboxDir;
    private String slot;

    /** Called from Rust via JNI on the native thread. */
    public static boolean launchFromNative(Activity activity, Intent intent) {
        try {
            activity.runOnUiThread(() -> activity.startActivity(intent));
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        mode = getIntent().getStringExtra("mode");
        mailboxDir = getIntent().getStringExtra("mailbox");
        slot = getIntent().getStringExtra("slot");
        if (slot == null) {
            slot = "save.msav";
        }
        if ("export".equals(mode)) {
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("application/octet-stream");
            intent.putExtra(Intent.EXTRA_TITLE, slot);
            startActivityForResult(intent, REQ_EXPORT);
        } else {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            startActivityForResult(intent, REQ_IMPORT);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        try {
            if (resultCode != RESULT_OK || data == null || data.getData() == null) {
                writeResult("cancel " + mode + "\n");
                return;
            }
            Uri uri = data.getData();
            if (requestCode == REQ_EXPORT) {
                Path payload = Paths.get(mailboxDir, "payload.bin");
                long copied = copyToUri(payload, uri);
                writePayloadResult("ok export " + slot + " " + copied + "\n", payload);
            } else {
                long copied = copyFromUri(uri, Paths.get(mailboxDir, "payload.bin"));
                String name = displayName(uri);
                writeResult("ok import " + name + " " + copied + "\n");
            }
        } catch (Exception e) {
            writeResult("error " + mode + " " + e.getClass().getSimpleName() + "\n");
        } finally {
            finish();
        }
    }

    /** Export reads payload.bin (pre-written by Rust) into the URI. */
    private long copyToUri(Path payload, Uri uri) throws Exception {
        long total = 0;
        try (InputStream in = Files.newInputStream(payload);
             OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) >= 0) {
                out.write(buf, 0, n);
                total += n;
            }
        }
        return total;
    }

    /** Import copies the picked URI into payload.bin for Rust to read. */
    private long copyFromUri(Uri uri, Path payload) throws Exception {
        ensureMailboxDir();
        long total = 0;
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(payload.toFile())) {
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) >= 0) {
                out.write(buf, 0, n);
                total += n;
            }
        }
        android.util.Log.i("MonkeyStoryTransfer", "import copied " + total + " bytes to " + payload);
        return total;
    }

    private void writePayloadResult(String header, Path payload) throws Exception {
        // payload.bin stays as the source copy; Rust's poll consumes
        // (deletes) both files after an import. For export the header
        // alone is the result and Rust deletes it on poll.
        writeResult(header);
    }

    private boolean ensureMailboxDir() {
        if (mailboxDir == null) {
            android.util.Log.e("MonkeyStoryTransfer", "mailbox extra missing");
            return false;
        }
        try {
            Path dir = Paths.get(mailboxDir);
            Files.createDirectories(dir);
            return Files.isDirectory(dir);
        } catch (Exception e) {
            android.util.Log.e("MonkeyStoryTransfer", "cannot create mailbox dir " + mailboxDir, e);
            return false;
        }
    }

    private void writeResult(String text) {
        if (!ensureMailboxDir()) {
            return;
        }
        try {
            Path result = Paths.get(mailboxDir, "result.txt");
            Files.write(result, text.getBytes(StandardCharsets.UTF_8));
            android.util.Log.i("MonkeyStoryTransfer", "mailbox result written: " + text.trim());
        } catch (Exception e) {
            android.util.Log.e("MonkeyStoryTransfer", "cannot write mailbox result", e);
        }
    }

    private String displayName(Uri uri) {
        String name = uri.getLastPathSegment();
        if (name == null || name.isEmpty()) {
            return "save.msav";
        }
        int slash = name.lastIndexOf('/');
        if (slash >= 0) {
            name = name.substring(slash + 1);
        }
        // Keep the mailbox header single-line and space-free.
        return name.replaceAll("\\s+", "_");
    }
}
