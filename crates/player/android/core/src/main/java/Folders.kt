// A folder of the phone as a library's source (E6b-D9, RECORD/2026-08-11.musikmatch-rust-migration.WIP.md,
// 2026-11-11 23:33 and after): chosen in Android's own folder picker, which grants the app that
// folder alone, for good (a persisted permission on its tree). Everything in it is reached through
// Android's document provider by the path relative to the folder: listing, small files, renames,
// and the files themselves opened for Rust's tag engine (their descriptors handed to it) and for the player
// (by their `content://` address). Nothing here asks for access to any other file. The walk lists
// eight folders at once through one client of the provider held for it, and a folder listed whole
// is not listed again to learn that a name is not in it (RECORD/2026-12-03.jackbird-rust-ui-
// engine.WIP.md, 2026-12-15), as the Makepad app's Folders.java does.

package es.germade.jackbird.player

import android.content.ContentProviderClient
import android.content.ContentResolver
import android.database.Cursor
import android.net.Uri
import android.os.RemoteException
import android.os.SystemClock
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.util.Log
import java.io.FileNotFoundException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.ExecutorCompletionService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** How many folders the walk lists at once. */
private const val WALKERS = 8

/** One entry of a folder: its path in the tree, its name, whether a folder, its size and date. */
data class Found(val path: String, val name: String, val folder: Boolean, val size: Long, val mtime: Long)

class Folders(private val resolver: ContentResolver) {
  /** Document ids by tree and path, filled as the tree is walked and looked up. */
  private val ids = ConcurrentHashMap<String, String>()

  /**
   * The folders listed whole (by tree and path) and those this app made: a name not in `ids` is
   * not in them, so a lookup does not list them again (a cover not written yet, looked for in
   * `.meta/covers/`, listed it whole each time). Forgotten with their ids when they move or go.
   * One another app adds a file to meanwhile shows it at its next listing, the next walk's.
   */
  private val listed: MutableSet<String> = ConcurrentHashMap.newKeySet()

  private val columns = arrayOf(
    Document.COLUMN_DOCUMENT_ID,
    Document.COLUMN_DISPLAY_NAME,
    Document.COLUMN_MIME_TYPE,
    Document.COLUMN_SIZE,
    Document.COLUMN_LAST_MODIFIED
  )

  private fun key(tree: Uri, path: String) = "$tree\n$path"

  /** Whether the app still holds the person's permission for this folder. */
  fun granted(tree: Uri): Boolean = resolver.persistedUriPermissions.any { it.uri == tree && it.isReadPermission }

  /** The folder's own name. */
  fun name(tree: Uri): String =
    resolver.query(DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree)), arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null)
      ?.use { if (it.moveToFirst()) it.getString(0) else null }
      ?: tree.lastPathSegment?.substringAfterLast(':')?.substringAfterLast('/') ?: "Folder"

  /**
   * The children of a document, as entries under `prefix`, asked through `client` when there is
   * one (no reference to the provider taken and given back for each folder), else through the
   * resolver, as when the client's provider went away. The folder is then known as listed whole.
   */
  private fun children(tree: Uri, parentId: String, prefix: String, client: ContentProviderClient? = null): List<Pair<Found, String>> {
    val uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId)
    val out = mutableListOf<Pair<Found, String>>()
    query(client, uri)?.use { cursor ->
      while (cursor.moveToNext()) {
        val id = cursor.getString(0) ?: continue
        val name = cursor.getString(1) ?: continue
        val folder = cursor.getString(2) == Document.MIME_TYPE_DIR
        val path = if (prefix.isEmpty()) name else "$prefix/$name"
        val size = if (cursor.isNull(3)) 0L else cursor.getLong(3)
        val mtime = if (cursor.isNull(4)) 0L else cursor.getLong(4)
        ids[key(tree, path)] = id
        out.add(Found(path, name, folder, size, mtime) to id)
      }
    }
    listed.add(key(tree, prefix))
    return out
  }

  private fun query(client: ContentProviderClient?, uri: Uri): Cursor? {
    if (client != null) {
      try {
        return client.query(uri, columns, null, null, null)
      } catch (gone: RemoteException) {
        // The provider's process went away: the resolver finds it again.
      }
    }
    return resolver.query(uri, columns, null, null, null)
  }

  /** A path's document id, looked up name by name from the folder when not known yet; null when it is not there. */
  private fun idOf(tree: Uri, path: String): String? {
    val clean = path.trim('/')
    if (clean.isEmpty()) return DocumentsContract.getTreeDocumentId(tree)
    ids[key(tree, clean)]?.let { return it }
    var parentId = DocumentsContract.getTreeDocumentId(tree)
    var prefix = ""
    for (name in clean.split('/')) {
      val here = if (prefix.isEmpty()) name else "$prefix/$name"
      val known = ids[key(tree, here)]
      if (known == null && key(tree, prefix) in listed) return null
      parentId = known ?: (children(tree, parentId, prefix).firstOrNull { it.first.name == name }?.second ?: return null)
      prefix = here
    }
    return parentId
  }

  private fun uriOf(tree: Uri, path: String): Uri? = idOf(tree, path)?.let { DocumentsContract.buildDocumentUriUsingTree(tree, it) }

  private fun need(tree: Uri, path: String): Uri = uriOf(tree, path) ?: throw FileNotFoundException(path)

  /**
   * Every file under the folder (not its folders), by path. The folders are listed [WALKERS] at
   * once, each one as soon as its parent is, through one client of the provider held for the walk
   * (an unstable one: the provider's process going away does not take this one with it). Its end
   * is said in the log, with how many folders were asked and how long it took
   * (`JACKBIRD-MEASURE walked`, which scripts/makepad-measure.mjs reads, as it reads the Makepad
   * app's `Folders.java`).
   */
  fun walk(tree: Uri): List<Found> {
    val started = SystemClock.elapsedRealtime()
    val files = mutableListOf<Found>()
    var folders = 0
    val walkers = Executors.newFixedThreadPool(WALKERS)
    val client = resolver.acquireUnstableContentProviderClient(tree)
    try {
      val listing = ExecutorCompletionService<List<Pair<Found, String>>>(walkers)
      val rootId = DocumentsContract.getTreeDocumentId(tree)
      listing.submit { children(tree, rootId, "", client) }
      var pending = 1
      while (pending > 0) {
        val entries = try {
          listing.take().get()
        } catch (failed: ExecutionException) {
          throw failed.cause ?: failed
        }
        pending -= 1
        folders += 1
        for ((found, childId) in entries) {
          if (found.folder) {
            listing.submit { children(tree, childId, found.path, client) }
            pending += 1
          } else {
            files.add(found)
          }
        }
      }
    } finally {
      walkers.shutdownNow()
      // A walk given up halfway: its folders still being listed end before the client is let go.
      try {
        walkers.awaitTermination(30, TimeUnit.SECONDS)
      } catch (interrupted: InterruptedException) {
        Thread.currentThread().interrupt()
      }
      client?.close()
    }
    Log.i("jackbird", "JACKBIRD-MEASURE walked folders=$folders files=${files.size} ms=${SystemClock.elapsedRealtime() - started}")
    return files.sortedBy { it.path }
  }

  /** The entries of one folder of the tree. */
  fun list(tree: Uri, path: String): List<Found> = children(tree, idOf(tree, path) ?: throw FileNotFoundException(path), path.trim('/')).map { it.first }

  /** One entry's kind, size and date; null when it is not there. */
  fun stat(tree: Uri, path: String): Found? {
    val uri = uriOf(tree, path) ?: return null
    return resolver.query(uri, columns, null, null, null)?.use { cursor ->
      if (!cursor.moveToFirst()) return@use null
      Found(
        path.trim('/'),
        cursor.getString(1) ?: "",
        cursor.getString(2) == Document.MIME_TYPE_DIR,
        if (cursor.isNull(3)) 0L else cursor.getLong(3),
        if (cursor.isNull(4)) 0L else cursor.getLong(4)
      )
    }
  }

  /** A file opened to be read as it goes (an upload: never all of it at once). */
  fun input(tree: Uri, path: String): java.io.InputStream =
    resolver.openInputStream(need(tree, path)) ?: throw FileNotFoundException(path)

  /** A small file's bytes. */
  fun read(tree: Uri, path: String): ByteArray =
    resolver.openInputStream(need(tree, path))?.use { it.readBytes() } ?: throw FileNotFoundException(path)

  /** A folder of the tree, made with the folders above it that are missing; its document id. */
  fun mkdir(tree: Uri, path: String): String {
    val clean = path.trim('/')
    idOf(tree, clean)?.let { return it }
    val parent = clean.substringBeforeLast('/', "")
    val parentId = mkdir(tree, parent)
    val made = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), Document.MIME_TYPE_DIR, clean.substringAfterLast('/'))
      ?: throw FileNotFoundException(clean)
    val id = DocumentsContract.getDocumentId(made)
    ids[key(tree, clean)] = id
    // Made now, so empty: nothing in it to list.
    listed.add(key(tree, clean))
    return id
  }

  /** Writes a small file whole, made if it is not there. */
  fun write(tree: Uri, path: String, bytes: ByteArray) {
    val clean = path.trim('/')
    val uri = uriOf(tree, clean) ?: run {
      val parentId = mkdir(tree, clean.substringBeforeLast('/', ""))
      val made = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), "application/octet-stream", clean.substringAfterLast('/'))
        ?: throw FileNotFoundException(clean)
      ids[key(tree, clean)] = DocumentsContract.getDocumentId(made)
      made
    }
    resolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } ?: throw FileNotFoundException(clean)
  }

  /** Removes a file or a folder. */
  fun delete(tree: Uri, path: String) {
    DocumentsContract.deleteDocument(resolver, need(tree, path))
    forget(tree, path)
  }

  /** Renames or moves an entry within the folder. */
  fun rename(tree: Uri, from: String, to: String) {
    val source = need(tree, from)
    val (fromParent, fromName) = from.trim('/').let { it.substringBeforeLast('/', "") to it.substringAfterLast('/') }
    val (toParent, toName) = to.trim('/').let { it.substringBeforeLast('/', "") to it.substringAfterLast('/') }
    var moved = source
    if (fromParent != toParent) {
      val targetId = mkdir(tree, toParent)
      moved = DocumentsContract.moveDocument(
        resolver,
        source,
        DocumentsContract.buildDocumentUriUsingTree(tree, idOf(tree, fromParent) ?: throw FileNotFoundException(fromParent)),
        DocumentsContract.buildDocumentUriUsingTree(tree, targetId)
      ) ?: throw FileNotFoundException(to)
    }
    // A provider that keeps the document's id on a rename gives back no new address: it is the same one.
    if (fromName != toName) moved = DocumentsContract.renameDocument(resolver, moved, toName) ?: moved
    forget(tree, from)
    ids[key(tree, to.trim('/'))] = DocumentsContract.getDocumentId(moved)
  }

  /** Forgets the ids at and under a path (it moved or went), and that the folders there were listed. */
  private fun forget(tree: Uri, path: String) {
    val at = key(tree, path.trim('/'))
    ids.keys.removeIf { it == at || it.startsWith("$at/") }
    listed.removeIf { it == at || it.startsWith("$at/") }
  }

  /** A file's `content://` address, for the player. */
  fun address(tree: Uri, path: String): String = need(tree, path).toString()

  /**
   * The file at a `content://` address (a song's, as `address` gives it), opened for Rust to read
   * (jackbird's own player decodes it, M0) and its descriptor given up.
   */
  fun detachAddress(address: String): Int =
    (resolver.openFileDescriptor(Uri.parse(address), "r") ?: throw FileNotFoundException(address)).detachFd()

  /**
   * A new, empty file beside `path`, in its folder, for a save whose new tags no longer fit in the
   * old ones' room (E6b-D9's second part): named after it, hidden (".<name>.jackbird-save", or as
   * the provider makes it unique), opened for Rust ("rw") and its descriptor given up. Its path and
   * its descriptor.
   */
  fun detachBeside(tree: Uri, path: String): Pair<String, Int> {
    val clean = path.trim('/')
    val parent = clean.substringBeforeLast('/', "")
    val wanted = ".${clean.substringAfterLast('/')}.jackbird-save"
    val parentId = idOf(tree, parent) ?: throw FileNotFoundException(parent)
    val made = DocumentsContract.createDocument(resolver, DocumentsContract.buildDocumentUriUsingTree(tree, parentId), "application/octet-stream", wanted)
      ?: throw FileNotFoundException(clean)
    val name = resolver.query(made, arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: wanted
    val madePath = if (parent.isEmpty()) name else "$parent/$name"
    ids[key(tree, madePath)] = DocumentsContract.getDocumentId(made)
    val fd = (resolver.openFileDescriptor(made, "rw") ?: throw FileNotFoundException(madePath)).detachFd()
    return madePath to fd
  }

  /**
   * Puts the file at `from` in the place of the one at `to`, in the same folder: the old one is
   * removed, then the new one takes its name. If the old one cannot be removed, the new one is, and
   * the old one is as it was. If the new one cannot then be renamed, it is kept, whole and checked:
   * it is the only copy, under its hidden name, and the error says so.
   */
  fun replace(tree: Uri, from: String, to: String) {
    val source = need(tree, from)
    val name = to.trim('/').substringAfterLast('/')
    try {
      DocumentsContract.deleteDocument(resolver, need(tree, to))
    } catch (error: Exception) {
      runCatching { DocumentsContract.deleteDocument(resolver, source) }
      forget(tree, from)
      throw error
    }
    forget(tree, to)
    val renamed = try {
      DocumentsContract.renameDocument(resolver, source, name) ?: source
    } catch (error: Exception) {
      throw java.io.IOException("$to was saved as $from, which could not take its name: ${error.message}", error)
    }
    forget(tree, from)
    ids[key(tree, to.trim('/'))] = DocumentsContract.getDocumentId(renamed)
  }

  /** Opens a file for Rust ("r", or "rw" to write its tags in place), and gives up its descriptor: Rust closes it. */
  fun detachFile(tree: Uri, path: String, write: Boolean): Int =
    (resolver.openFileDescriptor(need(tree, path), if (write) "rw" else "r") ?: throw FileNotFoundException(path)).detachFd()
}
