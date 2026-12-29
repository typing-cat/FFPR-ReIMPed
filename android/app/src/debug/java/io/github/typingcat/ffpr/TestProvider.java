package io.github.typingcat.ffpr;

import android.database.Cursor;
import android.database.MatrixCursor;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract.Document;
import android.provider.DocumentsContract.Root;
import android.provider.DocumentsProvider;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;

/**
 * Shows this app's own outer folder the way the apps that run the original show
 * theirs. Every other file comes as a stream, which can't be read back and forth.
 */
public class TestProvider extends DocumentsProvider {
    private File top() {
        return getContext().getExternalFilesDir(null);
    }

    private File at(String id) throws FileNotFoundException {
        if (id.contains("..")) {
            throw new FileNotFoundException(id);
        }
        return new File(top(), id);
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Cursor queryRoots(String[] want) {
        MatrixCursor c = new MatrixCursor(new String[] {Root.COLUMN_ROOT_ID, Root.COLUMN_DOCUMENT_ID, Root.COLUMN_TITLE, Root.COLUMN_FLAGS, Root.COLUMN_ICON});
        c.addRow(new Object[] {"test", "/", "Test runner", Root.FLAG_SUPPORTS_IS_CHILD, android.R.drawable.ic_menu_save});
        return c;
    }

    private MatrixCursor rows(String[] ids) throws FileNotFoundException {
        MatrixCursor c = new MatrixCursor(new String[] {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_FLAGS, Document.COLUMN_LAST_MODIFIED});
        for (String id : ids) {
            File f = at(id);
            c.addRow(new Object[] {id, id.equals("/") ? "Test runner" : f.getName(), f.isDirectory() ? Document.MIME_TYPE_DIR : "application/octet-stream", f.length(), 0, f.lastModified()});
        }
        return c;
    }

    @Override
    public Cursor queryDocument(String id, String[] want) throws FileNotFoundException {
        return rows(new String[] {id});
    }

    @Override
    public Cursor queryChildDocuments(String id, String[] want, String order) throws FileNotFoundException {
        String[] all = at(id).list();
        for (int i = 0; all != null && i < all.length; i++) {
            all[i] = (id.equals("/") ? "/" : id + "/") + all[i];
        }
        return rows(all == null ? new String[0] : all);
    }

    @Override
    public boolean isChildDocument(String in, String id) {
        return in.equals("/") || id.startsWith(in + "/");
    }

    @Override
    public ParcelFileDescriptor openDocument(String id, String mode, CancellationSignal s) throws FileNotFoundException {
        File f = at(id);
        if (f.getName().hashCode() % 2 == 0) {
            return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
        }
        try {
            ParcelFileDescriptor[] p = ParcelFileDescriptor.createPipe();
            new Thread(() -> {
                try (FileInputStream in = new FileInputStream(f); ParcelFileDescriptor.AutoCloseOutputStream out = new ParcelFileDescriptor.AutoCloseOutputStream(p[1])) {
                    GameFiles.copy(in, out);
                } catch (IOException e) {
                    android.util.Log.w("ffpr", "stream ended: " + e);
                }
            }).start();
            return p[0];
        } catch (IOException e) {
            throw new FileNotFoundException(e.getMessage());
        }
    }
}
