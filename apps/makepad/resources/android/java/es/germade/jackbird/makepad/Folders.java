// A folder of the phone, chosen in Android's own folder picker (Makepad's, which keeps the grant for good, to read
// and to write): the Flutter app's Folders.kt (crates/player/android/core) in Java, whole. Everything in it is
// reached through Android's document provider by the path relative to the folder, and a file is opened for Rust,
// its descriptor given up (crates/phone-fd takes it). Rust calls these from its own threads, with the activity as
// the context (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14 01:58 UTC). The walk lists eight folders
// at once through one client of the provider held for it, and a folder listed whole is not listed again to learn that a
// name is not in it (2026-12-15).

package es.germade.jackbird.makepad;

import android.content.ContentProviderClient;
import android.content.ContentResolver;
import android.content.Context;
import android.content.UriPermission;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.os.RemoteException;
import android.os.SystemClock;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

public final class Folders {
    /** Document ids by tree and path, filled as the tree is walked and looked up. */
    private static final ConcurrentHashMap<String, String> IDS = new ConcurrentHashMap<>();

    /**
     * The folders listed whole (by tree and path) and those this app made: a name not in IDS is not in them, so a
     * lookup does not list them again (a cover not written yet, looked for in `.meta/covers/`, listed it whole each
     * time). Forgotten with their ids when they move or go. One another app adds a file to meanwhile shows it at its
     * next listing, the next walk's.
     */
    private static final Set<String> LISTED = ConcurrentHashMap.newKeySet();

    /** How many folders the walk lists at once (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-15). */
    private static final int WALKERS = 8;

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

    /** Whether the app still holds the person's permission for this folder (it can be given up in Android's settings). */
    public static boolean granted(Context context, String address) {
        Uri tree = Uri.parse(address);
        for (UriPermission permission : context.getContentResolver().getPersistedUriPermissions()) {
            if (permission.getUri().equals(tree) && permission.isReadPermission()) return true;
        }
        return false;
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

    /** One row of a provider's cursor, as an entry under `prefix`; null when it has no id or name. */
    private static Found found(Cursor cursor, Uri tree, String prefix) {
        String id = cursor.getString(0);
        String name = cursor.getString(1);
        if (id == null || name == null) return null;
        boolean folder = Document.MIME_TYPE_DIR.equals(cursor.getString(2));
        String path = prefix.isEmpty() ? name : prefix + "/" + name;
        long size = cursor.isNull(3) ? 0L : cursor.getLong(3);
        long mtime = cursor.isNull(4) ? 0L : cursor.getLong(4);
        IDS.put(key(tree, path), id);
        return new Found(path, name, folder, size, mtime, id);
    }

    /** The children of a document, as entries under `prefix`. */
    private static List<Found> children(ContentResolver resolver, Uri tree, String parentId, String prefix) {
        return children(null, resolver, tree, parentId, prefix);
    }

    /**
     * The children of a document, as entries under `prefix`, asked through `client` when there is one (no reference to
     * the provider taken and given back for each folder), else through the resolver, as when the client's provider
     * went away. The folder is then known as listed whole.
     */
    private static List<Found> children(ContentProviderClient client, ContentResolver resolver, Uri tree, String parentId, String prefix) {
        Uri uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        List<Found> out = new ArrayList<>();
        try (Cursor cursor = query(client, resolver, uri)) {
            if (cursor == null) return out;
            while (cursor.moveToNext()) {
                Found one = found(cursor, tree, prefix);
                if (one != null) out.add(one);
            }
        }
        LISTED.add(key(tree, prefix));
        return out;
    }

    private static Cursor query(ContentProviderClient client, ContentResolver resolver, Uri uri) {
        if (client != null) {
            try {
                return client.query(uri, COLUMNS, null, null, null);
            } catch (RemoteException gone) {
                // The provider's process went away: the resolver finds it again.
            }
        }
        return resolver.query(uri, COLUMNS, null, null, null);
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
            if (id == null && !LISTED.contains(key(tree, prefix))) {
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

    private static Uri uriOf(ContentResolver resolver, Uri tree, String path) {
        String id = idOf(resolver, tree, path);
        return id == null ? null : DocumentsContract.buildDocumentUriUsingTree(tree, id);
    }

    private static Uri need(ContentResolver resolver, Uri tree, String path) throws FileNotFoundException {
        Uri uri = uriOf(resolver, tree, path);
        if (uri == null) throw new FileNotFoundException(path);
        return uri;
    }

    private static String trim(String path) {
        int start = 0, end = path.length();
        while (start < end && path.charAt(start) == '/') start++;
        while (end > start && path.charAt(end - 1) == '/') end--;
        return path.substring(start, end);
    }

    private static String parentOf(String clean) {
        int slash = clean.lastIndexOf('/');
        return slash < 0 ? "" : clean.substring(0, slash);
    }

    private static String nameOf(String clean) {
        return clean.substring(clean.lastIndexOf('/') + 1);
    }

    /** Entries as four strings each, so that no name's character can be mistaken for a separator: path, "1" for a folder, size, date (milliseconds). */
    private static String[] flat(List<Found> entries) {
        String[] out = new String[entries.size() * 4];
        for (int i = 0; i < entries.size(); i++) {
            Found found = entries.get(i);
            out[i * 4] = found.path;
            out[i * 4 + 1] = found.folder ? "1" : "0";
            out[i * 4 + 2] = Long.toString(found.size);
            out[i * 4 + 3] = Long.toString(found.mtime);
        }
        return out;
    }

    /**
     * Every file under the folder (not its folders), sorted by path, as `flat` gives them. The folders are listed
     * `WALKERS` at once, each one as soon as its parent is, through one client of the provider held for the walk (an
     * unstable one: the provider's process going away does not take this one with it); in Android's emulator, eight
     * at once listed a folder in a quarter of the time of one at a time (RECORD/2026-12-03.jackbird-rust-ui-
     * engine.WIP.md, 2026-12-15 02:30 UTC). Its end is said in the log, with how many folders were asked and how
     * long it took (`JACKBIRD-MEASURE walked`, which scripts/makepad-measure.mjs reads, as it reads the Flutter
     * app's `Folders.kt`).
     */
    public static String[] walk(Context context, String address) {
        long started = SystemClock.elapsedRealtime();
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        List<Found> files = new ArrayList<>();
        int folders = 0;
        ExecutorService walkers = Executors.newFixedThreadPool(WALKERS);
        ContentProviderClient client = resolver.acquireUnstableContentProviderClient(tree);
        try {
            ExecutorCompletionService<List<Found>> listed = new ExecutorCompletionService<>(walkers);
            String rootId = DocumentsContract.getTreeDocumentId(tree);
            listed.submit(() -> children(client, resolver, tree, rootId, ""));
            int pending = 1;
            while (pending > 0) {
                List<Found> entries = next(listed);
                pending -= 1;
                folders += 1;
                for (Found found : entries) {
                    if (found.folder) {
                        listed.submit(() -> children(client, resolver, tree, found.id, found.path));
                        pending += 1;
                    } else {
                        files.add(found);
                    }
                }
            }
        } finally {
            walkers.shutdownNow();
            try {
                // A walk given up halfway: its folders still being listed end before the client is let go.
                walkers.awaitTermination(30, TimeUnit.SECONDS);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            }
            if (client != null) client.close();
        }
        Collections.sort(files, (a, b) -> a.path.compareTo(b.path));
        Log.i("jackbird", "JACKBIRD-MEASURE walked folders=" + folders + " files=" + files.size() + " ms=" + (SystemClock.elapsedRealtime() - started));
        return flat(files);
    }

    /** The next folder listed by the walk's threads; what failed there, thrown here. */
    private static List<Found> next(ExecutorCompletionService<List<Found>> listed) {
        try {
            return listed.take().get();
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("the walk was interrupted", interrupted);
        } catch (ExecutionException failed) {
            Throwable cause = failed.getCause();
            if (cause instanceof RuntimeException) throw (RuntimeException) cause;
            if (cause instanceof Error) throw (Error) cause;
            throw new IllegalStateException(cause);
        }
    }

    /** The entries of one folder of the tree, as `flat` gives them. */
    public static String[] list(Context context, String address, String path) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        String id = idOf(resolver, tree, path);
        if (id == null) throw new FileNotFoundException(path);
        return flat(children(resolver, tree, id, trim(path)));
    }

    /** One entry, as `flat` gives it; null when it is not there. */
    public static String[] stat(Context context, String address, String path) {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        Uri uri = uriOf(resolver, tree, path);
        if (uri == null) return null;
        String clean = trim(path);
        try (Cursor cursor = resolver.query(uri, COLUMNS, null, null, null)) {
            if (cursor == null || !cursor.moveToFirst()) return null;
            Found found = found(cursor, tree, parentOf(clean));
            if (found == null) return null;
            List<Found> one = new ArrayList<>();
            one.add(new Found(clean, found.name, found.folder, found.size, found.mtime, found.id));
            return flat(one);
        }
    }

    /** A small file's bytes. */
    public static byte[] read(Context context, String address, String path) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        try (InputStream input = resolver.openInputStream(need(resolver, Uri.parse(address), path))) {
            if (input == null) throw new FileNotFoundException(path);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[64 * 1024];
            for (int read = input.read(buffer); read >= 0; read = input.read(buffer)) out.write(buffer, 0, read);
            return out.toByteArray();
        }
    }

    /** A folder of the tree, made with the folders above it that are missing; its document id. */
    private static String made(ContentResolver resolver, Uri tree, String path) throws FileNotFoundException {
        String clean = trim(path);
        String known = idOf(resolver, tree, clean);
        if (known != null) return known;
        String parentId = made(resolver, tree, parentOf(clean));
        Uri made = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), Document.MIME_TYPE_DIR, nameOf(clean));
        if (made == null) throw new FileNotFoundException(clean);
        String id = DocumentsContract.getDocumentId(made);
        IDS.put(key(tree, clean), id);
        // Made now, so empty: nothing in it to list.
        LISTED.add(key(tree, clean));
        return id;
    }

    /** A folder made, and those above it. */
    public static void mkdir(Context context, String address, String path) throws FileNotFoundException {
        made(context.getContentResolver(), Uri.parse(address), path);
    }

    /** Writes a small file whole, made if it is not there. */
    public static void write(Context context, String address, String path, byte[] bytes) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        String clean = trim(path);
        Uri uri = uriOf(resolver, tree, clean);
        if (uri == null) {
            String parentId = made(resolver, tree, parentOf(clean));
            uri = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), "application/octet-stream", nameOf(clean));
            if (uri == null) throw new FileNotFoundException(clean);
            IDS.put(key(tree, clean), DocumentsContract.getDocumentId(uri));
        }
        try (OutputStream output = resolver.openOutputStream(uri, "wt")) {
            if (output == null) throw new FileNotFoundException(clean);
            output.write(bytes);
        }
    }

    /** Removes a file or a folder. */
    public static void delete(Context context, String address, String path) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        DocumentsContract.deleteDocument(resolver, need(resolver, tree, path));
        forget(tree, path);
    }

    /** Renames or moves an entry within the folder. */
    public static void rename(Context context, String address, String from, String to) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        Uri source = need(resolver, tree, from);
        String fromClean = trim(from), toClean = trim(to);
        String fromParent = parentOf(fromClean), toParent = parentOf(toClean);
        Uri moved = source;
        if (!fromParent.equals(toParent)) {
            String targetId = made(resolver, tree, toParent);
            String fromParentId = idOf(resolver, tree, fromParent);
            if (fromParentId == null) throw new FileNotFoundException(fromParent);
            moved = DocumentsContract.moveDocument(
                resolver,
                source,
                DocumentsContract.buildDocumentUriUsingTree(tree, fromParentId),
                DocumentsContract.buildDocumentUriUsingTree(tree, targetId));
            if (moved == null) throw new FileNotFoundException(to);
        }
        // A provider that keeps the document's id on a rename gives back no new address: it is the same one.
        if (!nameOf(fromClean).equals(nameOf(toClean))) {
            Uri renamed = DocumentsContract.renameDocument(resolver, moved, nameOf(toClean));
            if (renamed != null) moved = renamed;
        }
        forget(tree, from);
        IDS.put(key(tree, toClean), DocumentsContract.getDocumentId(moved));
    }

    /** Forgets the ids at and under a path (it moved or went), and that the folders there were listed. */
    private static void forget(Uri tree, String path) {
        String at = key(tree, trim(path));
        IDS.keySet().removeIf(known -> known.equals(at) || known.startsWith(at + "/"));
        LISTED.removeIf(known -> known.equals(at) || known.startsWith(at + "/"));
    }

    /** A file's `content://` address, for a player. */
    public static String address(Context context, String address, String path) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        return need(resolver, Uri.parse(address), path).toString();
    }

    /** The file at a `content://` address (a song's, as `address` gives it), opened for Rust to read; its descriptor given up. */
    public static int detachAddress(Context context, String address) throws FileNotFoundException {
        ParcelFileDescriptor opened = context.getContentResolver().openFileDescriptor(Uri.parse(address), "r");
        if (opened == null) throw new FileNotFoundException(address);
        return opened.detachFd();
    }

    /**
     * A new, empty file beside `path`, in its folder, for a save whose new tags no longer fit in the old ones' room:
     * named after it, hidden (".<name>.jackbird-save", or as the provider makes it unique), opened for Rust ("rw")
     * and its descriptor given up. Its path, and its descriptor as text.
     */
    public static String[] detachBeside(Context context, String address, String path) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        String clean = trim(path);
        String parent = parentOf(clean);
        String wanted = "." + nameOf(clean) + ".jackbird-save";
        String parentId = idOf(resolver, tree, parent);
        if (parentId == null) throw new FileNotFoundException(parent);
        Uri made = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), "application/octet-stream", wanted);
        if (made == null) throw new FileNotFoundException(clean);
        String name = wanted;
        try (Cursor cursor = resolver.query(made, new String[] {Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst() && cursor.getString(0) != null) name = cursor.getString(0);
        }
        String madePath = parent.isEmpty() ? name : parent + "/" + name;
        IDS.put(key(tree, madePath), DocumentsContract.getDocumentId(made));
        ParcelFileDescriptor opened = resolver.openFileDescriptor(made, "rw");
        if (opened == null) throw new FileNotFoundException(madePath);
        return new String[] {madePath, Integer.toString(opened.detachFd())};
    }

    /**
     * Puts the file at `from` in the place of the one at `to`, in the same folder: the old one is removed, then the
     * new one takes its name. If the old one cannot be removed, the new one is, and the old one is as it was. If the
     * new one cannot then be renamed, it is kept, whole and checked: it is the only copy, under its hidden name, and
     * the error says so.
     */
    public static void replace(Context context, String address, String from, String to) throws IOException {
        ContentResolver resolver = context.getContentResolver();
        Uri tree = Uri.parse(address);
        Uri source = need(resolver, tree, from);
        String name = nameOf(trim(to));
        try {
            DocumentsContract.deleteDocument(resolver, need(resolver, tree, to));
        } catch (IOException | RuntimeException error) {
            try {
                DocumentsContract.deleteDocument(resolver, source);
            } catch (IOException | RuntimeException ignored) {
                // The new one stays under its hidden name; the old one is as it was.
            }
            forget(tree, from);
            throw error;
        }
        forget(tree, to);
        Uri renamed;
        try {
            renamed = DocumentsContract.renameDocument(resolver, source, name);
        } catch (IOException | RuntimeException error) {
            throw new IOException(to + " was saved as " + from + ", which could not take its name: " + error.getMessage(), error);
        }
        if (renamed == null) renamed = source;
        forget(tree, from);
        IDS.put(key(tree, trim(to)), DocumentsContract.getDocumentId(renamed));
    }

    /** A file of the folder opened for Rust ("r", or "rw" to write its tags in place), its descriptor given up: Rust closes it. */
    public static int detachFile(Context context, String address, String path, boolean write) throws FileNotFoundException {
        ContentResolver resolver = context.getContentResolver();
        ParcelFileDescriptor opened = resolver.openFileDescriptor(need(resolver, Uri.parse(address), path), write ? "rw" : "r");
        if (opened == null) throw new FileNotFoundException(path);
        return opened.detachFd();
    }
}
