package io.github.sxpsimon.handwriting;

import org.junit.Test;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;
import static org.junit.Assert.*;

public final class DocumentBytesTest {
    private static final class GeneratedStream extends InputStream {
        final int size;
        int consumed;
        GeneratedStream(int size) { this.size = size; }
        @Override public int read() { return consumed++ < size ? 7 : -1; }
        @Override public int read(byte[] buffer, int offset, int length) {
            int count = Math.min(length, size - consumed);
            if (count == 0) return -1;
            java.util.Arrays.fill(buffer, offset, offset + count, (byte) 7);
            consumed += count;
            return count;
        }
    }

    @Test public void smallUnknownSizeReadsExactly() throws Exception {
        byte[] source = {37, 80, 68, 70};
        assertArrayEquals(source, DocumentBytes.read(new ByteArrayInputStream(source), -1));
    }

    @Test public void declaredOversizeNeverReadsProvider() {
        GeneratedStream source = new GeneratedStream(10);
        assertThrows(DocumentBytes.TooLarge.class,
            () -> DocumentBytes.read(source, DocumentBytes.MAX_BYTES + 1L));
        assertEquals(0, source.consumed);
    }

    @Test public void exactLimitIsAccepted() throws Exception {
        GeneratedStream source = new GeneratedStream(DocumentBytes.MAX_BYTES);
        byte[] bytes = DocumentBytes.read(source, -1);
        assertEquals(DocumentBytes.MAX_BYTES, bytes.length);
        assertEquals(7, bytes[bytes.length - 1]);
    }

    @Test public void unknownAndIncorrectSizesStopAtOneByteOverLimit() {
        for (long declaredSize : new long[] {-1, 0, 1, DocumentBytes.MAX_BYTES}) {
            GeneratedStream source = new GeneratedStream(DocumentBytes.MAX_BYTES + 10000);
            assertThrows(DocumentBytes.TooLarge.class, () -> DocumentBytes.read(source, declaredSize));
            assertEquals(DocumentBytes.MAX_BYTES + 1, source.consumed);
        }
    }

    @Test public void emptyAndInterruptedStreamsFail() {
        assertThrows(IOException.class,
            () -> DocumentBytes.read(new ByteArrayInputStream(new byte[0]), 0));
        GeneratedStream source = new GeneratedStream(20);
        Thread.currentThread().interrupt();
        try {
            assertThrows(InterruptedIOException.class, () -> DocumentBytes.read(source, -1));
            assertEquals(0, source.consumed);
        } finally {
            Thread.interrupted();
        }
    }

    @Test public void providerFailureDoesNotReturnPartialBytes() {
        IOException failure = new IOException("Provider disconnected");
        InputStream source = new InputStream() {
            @Override public int read() throws IOException { throw failure; }
        };
        assertSame(failure, assertThrows(IOException.class, () -> DocumentBytes.read(source, -1)));
    }
}
