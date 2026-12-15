// What Android's document provider costs, timed on a folder of the phone the app was granted, one way against another
// (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, 2026-12-14 21:49 and 23:21): listing folders one at a time
// or eight at once, through the ContentResolver or through one ContentProviderClient held; and opening files eight at
// once in their sorted order (as the engine reads them today) or interleaved across their folders (MediaProvider
// scans each file opened, holding a lock on its folder), one at a time for the cost of one. Each way is timed on
// folders and files of its own, none read before by this run, so that no cache of an earlier way helps it. It only
// reads: nothing is written. The app opens no folder of its session meanwhile (main.rs), and says each result in the
// log (`JACKBIRD-BENCH …`, read by scripts/makepad-measure.mjs `--bench`).

package es.germade.jackbird.makepad;

import android.content.ContentProviderClient;
import android.content.ContentResolver;
import android.content.Context;
import android.content.UriPermission;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.system.Os;
import android.util.Log;
import java.io.FileNotFoundException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

public final class FolderBench {
    /** How many at once in the ways that are not one at a time: as many as the engine's threads that read tags. */
    private static final int THREADS = 8;
    /** Folders listed by each way of listing. */
    private static final int FOLDERS = 100;
    /** Files opened by each way of opening. */
    private static final int FILES = 400;

    private static final String[] COLUMNS = {
        Document.COLUMN_DOCUMENT_ID,
        Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE,
        Document.COLUMN_SIZE,
        Document.COLUMN_LAST_MODIFIED,
    };

    private FolderBench() {}

    private static void say(String text) {
        Log.i("jackbird", "JACKBIRD-BENCH " + text.replace('\n', ' '));
    }

    /** A folder of the tree: its document id and its path under the part timed. */
    private static final class Folder {
        final String id, path;

        Folder(String id, String path) {
            this.id = id;
            this.path = path;
        }
    }

    /** The files of one folder, by path, each by its document id, sorted by name. */
    private static final class Files {
        final String path;
        final List<String> ids;

        Files(String path, List<String> ids) {
            this.path = path;
            this.ids = ids;
        }
    }

    /** What a listing found: the folders in it, and its files (none: an empty list). */
    private static final class Listed {
        final List<Folder> folders = new ArrayList<>();
        Files files;
        int rows;
    }

    /** A query through the resolver, or through a client held. */
    private interface Query {
        Cursor query(Uri uri) throws Exception;
    }

    /** An open through the resolver, or through a client held. */
    private interface Open {
        ParcelFileDescriptor open(Uri uri) throws Exception;
    }

    /** Times every way on the folder `folder` of the phone's Music the app was granted, at `under` in it. */
    public static void run(Context context, String folder, String under) {
        try {
            bench(context.getContentResolver(), folder, under);
            say("done");
        } catch (Throwable error) {
            say("error " + error);
        }
    }

    private static void bench(ContentResolver resolver, String folder, String under) throws Exception {
        Uri tree = granted(resolver, folder);
        Query viaResolver = uri -> resolver.query(uri, COLUMNS, null, null, null);
        Open openViaResolver = uri -> resolver.openFileDescriptor(uri, "r");

        // The part timed, found by its names from the folder.
        String start = DocumentsContract.getTreeDocumentId(tree);
        for (String name : under.split("/")) {
            if (name.isEmpty()) continue;
            String found = null;
            for (Folder child : list(viaResolver, tree, new Folder(start, "")).folders) {
                if (child.path.equals(name)) found = child.id;
            }
            if (found == null) throw new FileNotFoundException(under + " in " + folder);
            start = found;
        }
        say("folder " + folder + (under.isEmpty() ? "" : "/" + under));

        // Folders not listed yet, enough for each way of listing; the files of those listed meanwhile are not used.
        long began = SystemClock.elapsedRealtime();
        ArrayDeque<Folder> frontier = new ArrayDeque<>();
        frontier.add(new Folder(start, ""));
        int found = 0;
        while (!frontier.isEmpty() && frontier.size() < 4 * FOLDERS) {
            frontier.addAll(list(viaResolver, tree, frontier.removeFirst()).folders);
            found += 1;
        }
        say("found folders=" + found + " ms=" + (SystemClock.elapsedRealtime() - began));
        int each = Math.min(FOLDERS, frontier.size() / 4);
        if (each < 2) throw new FileNotFoundException("too few folders to time: " + frontier.size());

        // Each way of listing its own folders, dealt in turn so that each gets the same mix.
        List<Folder> unlisted = new ArrayList<>(frontier);
        List<Files> listed = Collections.synchronizedList(new ArrayList<>());
        String authority = tree.getAuthority();
        for (int way = 0; way < 4; way++) {
            List<Folder> mine = new ArrayList<>();
            for (int at = way; at < 4 * each; at += 4) mine.add(unlisted.get(at));
            boolean together = way >= 2, held = way % 2 == 1;
            ContentProviderClient client = held ? resolver.acquireContentProviderClient(authority) : null;
            try {
                Query query = held ? uri -> client.query(uri, COLUMNS, null, null, null) : viaResolver;
                AtomicInteger rows = new AtomicInteger();
                long ms = timed(mine.size(), together ? THREADS : 1, at -> {
                    Listed one = list(query, tree, mine.get(at));
                    rows.addAndGet(one.rows);
                    if (one.files != null) listed.add(one.files);
                });
                say("list threads=" + (together ? THREADS : 1) + " via=" + (held ? "client" : "resolver")
                    + " folders=" + mine.size() + " rows=" + rows.get() + " ms=" + ms);
            } finally {
                if (client != null) client.close();
            }
        }

        // Each way of opening its own files, its folders dealt in turn until each has enough.
        List<Files> folders = new ArrayList<>(listed);
        Collections.sort(folders, (a, b) -> a.path.compareTo(b.path));
        int files = 0;
        for (Files one : folders) files += one.ids.size();
        int wanted = Math.min(FILES, files / 4);
        if (wanted < 2) throw new FileNotFoundException("too few files to time: " + files);
        List<List<Files>> dealt = new ArrayList<>();
        int[] counts = new int[4];
        for (int way = 0; way < 4; way++) dealt.add(new ArrayList<>());
        for (Files one : folders) {
            // To the way with the fewest files yet, while one still wants some.
            int least = 0;
            for (int way = 1; way < 4; way++) if (counts[way] < counts[least]) least = way;
            if (counts[least] >= wanted) break;
            dealt.get(least).add(one);
            counts[least] += one.ids.size();
        }
        String[][] ways = {
            {"8", "sorted", "resolver"},
            {"8", "interleaved", "resolver"},
            {"8", "interleaved", "client"},
            {"1", "sorted", "resolver"},
        };
        for (int way = 0; way < 4; way++) {
            int threads = Integer.parseInt(ways[way][0]);
            boolean interleaved = ways[way][1].equals("interleaved"), held = ways[way][2].equals("client");
            List<Uri> uris = new ArrayList<>();
            for (String id : order(dealt.get(way), interleaved, wanted)) {
                uris.add(DocumentsContract.buildDocumentUriUsingTree(tree, id));
            }
            ContentProviderClient client = held ? resolver.acquireContentProviderClient(authority) : null;
            try {
                Open open = held ? uri -> client.openFile(uri, "r") : openViaResolver;
                AtomicInteger failed = new AtomicInteger();
                AtomicReference<String> why = new AtomicReference<>();
                long ms = timed(uris.size(), threads, at -> {
                    try (ParcelFileDescriptor opened = open.open(uris.get(at))) {
                        if (opened == null) throw new FileNotFoundException(uris.get(at).toString());
                        // The head, as the engine reads a song's tags first.
                        Os.read(opened.getFileDescriptor(), new byte[4096], 0, 4096);
                    } catch (Exception error) {
                        failed.incrementAndGet();
                        why.compareAndSet(null, error.toString());
                    }
                });
                say("open threads=" + threads + " order=" + ways[way][1] + " via=" + ways[way][2]
                    + " files=" + uris.size() + " folders=" + dealt.get(way).size() + " failed=" + failed.get()
                    + " ms=" + ms + (why.get() == null ? "" : " first=" + why.get()));
            } finally {
                if (client != null) client.close();
            }
        }
    }

    /** The grant the app holds on the folder `folder` of the phone's Music (its tree's id ends with its name). */
    private static Uri granted(ContentResolver resolver, String folder) throws FileNotFoundException {
        for (UriPermission permission : resolver.getPersistedUriPermissions()) {
            Uri uri = permission.getUri();
            if (!permission.isReadPermission() || !DocumentsContract.isTreeUri(uri)) continue;
            String id = DocumentsContract.getTreeDocumentId(uri);
            if (id.equals(folder) || id.endsWith("/" + folder) || id.endsWith(":" + folder)) return uri;
        }
        throw new FileNotFoundException("no grant for " + folder + ": open it in the app first");
    }

    /** One folder's children, through `query`. */
    private static Listed list(Query query, Uri tree, Folder folder) throws Exception {
        Listed listed = new Listed();
        List<String> files = new ArrayList<>();
        List<String> names = new ArrayList<>();
        try (Cursor cursor = query.query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder.id))) {
            if (cursor == null) throw new FileNotFoundException(folder.path);
            while (cursor.moveToNext()) {
                listed.rows += 1;
                String id = cursor.getString(0), name = cursor.getString(1);
                // Hidden ones left out: the folder's `.meta/` is the app's, not songs.
                if (id == null || name == null || name.startsWith(".")) continue;
                String path = folder.path.isEmpty() ? name : folder.path + "/" + name;
                if (Document.MIME_TYPE_DIR.equals(cursor.getString(2))) {
                    listed.folders.add(new Folder(id, path));
                } else {
                    names.add(name + "\n" + id);
                }
            }
        }
        Collections.sort(names);
        for (String one : names) files.add(one.substring(one.indexOf('\n') + 1));
        if (!files.isEmpty()) listed.files = new Files(folder.path, files);
        return listed;
    }

    /** The files of `folders`, `wanted` of them: one folder after another, or the first of each, then the second… */
    private static List<String> order(List<Files> folders, boolean interleaved, int wanted) {
        List<String> out = new ArrayList<>();
        if (!interleaved) {
            for (Files one : folders) out.addAll(one.ids);
        } else {
            for (int at = 0; out.size() < wanted; at++) {
                boolean any = false;
                for (Files one : folders) {
                    if (at < one.ids.size()) {
                        out.add(one.ids.get(at));
                        any = true;
                    }
                }
                if (!any) break;
            }
        }
        return out.size() > wanted ? new ArrayList<>(out.subList(0, wanted)) : out;
    }

    /** One step of a way, by its index. */
    private interface Step {
        void run(int at) throws Exception;
    }

    /** `count` steps on `threads` threads, each taking the next; how long, in milliseconds. */
    private static long timed(int count, int threads, Step step) throws Exception {
        AtomicInteger next = new AtomicInteger();
        ExecutorService pool = Executors.newFixedThreadPool(threads);
        try {
            long began = SystemClock.elapsedRealtime();
            List<Future<Object>> running = new ArrayList<>();
            for (int thread = 0; thread < threads; thread++) {
                running.add(pool.submit(() -> {
                    for (int at = next.getAndIncrement(); at < count; at = next.getAndIncrement()) step.run(at);
                    return null;
                }));
            }
            for (Future<Object> one : running) one.get();
            return SystemClock.elapsedRealtime() - began;
        } finally {
            pool.shutdownNow();
        }
    }
}
