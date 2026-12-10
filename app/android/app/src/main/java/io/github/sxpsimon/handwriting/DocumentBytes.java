package io.github.sxpsimon.handwriting;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;

/** Bounded reader shared by providers with known, missing, or inaccurate sizes. */
final class DocumentBytes {
    // Match the mobile bridge's ImportLimits.max_file_bytes in src/api.rs.
    static final int MAX_BYTES = 16 * 1024 * 1024;

    static final class TooLarge extends IOException {}

    static byte[] read(InputStream input, long declaredSize) throws IOException {
        if (declaredSize > MAX_BYTES) throw new TooLarge();
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[16384];
        int total = 0;
        while (true) {
            if (Thread.currentThread().isInterrupted()) throw new InterruptedIOException();
            // Read at most one byte beyond the limit, including for dishonest metadata.
            int count = input.read(buffer, 0, Math.min(buffer.length, MAX_BYTES - total + 1));
            if (count < 0) break;
            if (count == 0) continue;
            if (count > MAX_BYTES - total) throw new TooLarge();
            output.write(buffer, 0, count);
            total += count;
        }
        if (total == 0) throw new IOException("Empty document");
        return output.toByteArray();
    }

    private DocumentBytes() {}
}
