// A folder of the phone, chosen in Android's own folder picker (Makepad's, which keeps the grant for good): its
// reading side, from the Flutter app's Folders.kt (crates/player/android/core). Everything in it is reached through
// Android's document provider by the path relative to the folder, and a file is opened for Rust, its descriptor
// given up (crates/phone-fd takes it). The writing side comes with M2's editor
// (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14 01:20 UTC).

package es.germade.jackbird.makepad;

import android.content.ContentResolver;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import java.io.FileNotFoundException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;

public final class Folders {
    /** Document ids by tree and path, filled as the tree is walked and looked up. */
    private static final ConcurrentHashMap<String, String> IDS = new ConcurrentHashMap<>();

    private static final String[] COLUMNS = {
        Document.COLUMN_DOCUMENT_ID,
        Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE,
        Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED,
    };

    private Folders() {}

    /** One entry of a folder: its path in the tree, its name, whether a folder, its size and date, its id. */
    private static final class Found {
        final String path, name, id;
        final boolean folder;
        final long size, mtime;

        Found(String path, String name, boolean folder, long size, long mtime, String id) {
            this.path = path;
            this.name = name;
            this.folder = folder;
            this.size = size;
            this.mtime = mtime;
            this.id = id;
        }
    }

    private static String key(Uri tree, String path) {
        return tree + "\n" + path;
    }

    /** The folder's own name. */
    public static String name(Context context, String address) {
        Uri tree = Uri.parse(address);
        Uri root = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
        try (Cursor cursor = context.getContentResolver().query(root, new String[] {Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && cursor.getString(0) != null) return cursor.getString(0);
        }
        // A provider with no name for it: the last part of its address ("primary:Music/Rock" is "Rock").
        String last = tree.getLastPathSegment();
        if (last == null) return "";
        last = last.substring(last.lastIndexOf(':') + 1);
        return last.substring(last.lastIndexOf('/') + 1);
    }

    /** The children of a document, as entries under `prefix`. */
    private static List<Found> children(ContentResolver resolver, Uri tree, String parentId, String prefix) {
        Uri uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        List<Found> out = new ArrayList<>();
        try (Cursor cursor = resolver.query(uri, COLUMNS, null, null, null)) {
            if (cursor == null) return out;
            while (cursor.moveToNext()) {
                String id = cursor.getString(0);
                String name = cursor.getString(1);
                if (id == null || name == null) continue;
                boolean folder = Document.MIME_TYPE_DIR.equals(cursor.getString(2));
                String path = prefix.isEmpty() ? name : prefix + "/" + name;
                long size = cursor.isNull(3) ? 0L : cursor.getLong(3);
                long mtime = cursor.isNull(4) ? 0L : cursor.getLong(4);
                IDS.put(key(tree, path), id);
                out.add(new Found(path, name, folder, size, mtime, id));
            }
        }
        return out;
    }

    /** A path's document id, looked up name by name from the folder when not known yet; null when it is not there. */
    private static String idOf(ContentResolver resolver, Uri tree, String path) {
        String clean = trim(path);
        String parentId = DocumentsContract.getTreeDocumentId(tree);
        if (clean.isEmpty()) return parentId;
        String known = IDS.get(key(tree, clean));
        if (known != null) return known;
        String prefix = "";
        for (String name : clean.split("/")) {
            String here = prefix.isEmpty() ? name : prefix + "/" + name;
            String id = IDS.get(key(tree, here));
            if (id == null) {
                for (Found child : children(resolver, tree, parentId, prefix)) {
                    if (child.name.equals(name)) id = child.id;
                }
            }
            if (id == null) return null;
            parentId = id;
            prefix = here;
        }
        return parentId;
    }

    private static String trim(String path) {
        int start = 0, end = path.length();
        while (start < end && path.charAt(start) == '/') start++;
        while (end > start && path.charAt(end - 1) == '/') end--;
        return path.substring(start, end);
    }

    /**
     * Every file under the folder (not its folders), sorted by path: three strings each, its path, its size and its
     * date (milliseconds), so that no name's character can be mistaken for a separator.
     */
    public static String[] walk(Context context, String address) {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        List<Found> files = new ArrayList<>();
        ArrayDeque<String[]> pending = new ArrayDeque<>();
        pending.add(new String[] {DocumentsContract.getTreeDocumentId(tree), ""});
        while (!pending.isEmpty()) {
            String[] next = pending.removeFirst();
            for (Found found : children(resolver, tree, next[0], next[1])) {
                if (found.folder) pending.add(new String[] {found.id, found.path});
                else files.add(found);
            }
        }
        Collections.sort(files, (a, b) -> a.path.compareTo(b.path));
        String[] out = new String[files.size() * 3];
        for (int i = 0; i < files.size(); i++) {
            Found found = files.get(i);
            out[i * 3] = found.path;
            out[i * 3 + 1] = Long.toString(found.size);
            out[i * 3 + 2] = Long.toString(found.mtime);
        }
        return out;
    }

    /** A file of the folder opened for Rust to read, its descriptor given up: Rust closes it. */
    public static int detachFile(Context context, String address, String path) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        String id = idOf(resolver, tree, path);
        if (id == null) throw new FileNotFoundException(path);
        ParcelFileDescriptor opened = resolver.openFileDescriptor(DocumentsContract.buildDocumentUriUsingTree(tree, id), "r");
        if (opened == null) throw new FileNotFoundException(path);
        return opened.detachFd();
    }
}
