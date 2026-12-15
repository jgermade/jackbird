//! The app's Java (`resources/android/java/`), called from Rust: a folder of the phone (`Folders`), read and
//! written; Android's mixer for a USB DAC (`BitPerfect`); and the player's session (`Playing`). Through the
//! application's context and the JavaVM Makepad keeps, which `robius-android-env` hands out, so the calls go on with no
//! activity (the app swiped away while it plays); no unsafe code. Java never calls Rust: a thread of Rust's waits in
//! `Playing.next()` for each key, and each change of the phone's volume.

use jackbird_core::{Entry, Error, Stat, Tree};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JValue};
use std::fs::File;
use std::sync::OnceLock;

const FOLDERS: &str = "es.germade.jackbird.makepad.Folders";
const PLAYING: &str = "es.germade.jackbird.makepad.Playing";
const BIT_PERFECT: &str = "es.germade.jackbird.makepad.BitPerfect";
const FOLDER_BENCH: &str = "es.germade.jackbird.makepad.FolderBench";
const CONTEXT_STRING: &str = "(Landroid/content/Context;Ljava/lang/String;)";

/// What Java said when it threw, or why it could not be asked.
fn said(env: &mut JNIEnv, error: jni::errors::Error) -> String {
    if let jni::errors::Error::JavaException = error {
        if let Ok(thrown) = env.exception_occurred() {
            let _ = env.exception_clear();
            if let Ok(text) = env
                .call_method(&thrown, "toString", "()Ljava/lang/String;", &[])
                .and_then(|text| text.l())
                && let Ok(text) = env.get_string(&JString::from(text))
            {
                return String::from(text);
            }
        }
        let _ = env.exception_clear();
    }
    error.to_string()
}

/// Runs `f` with Java's environment and the application's context, on this thread (attached to Java for good the
/// first time), in a frame of its own whose local references are freed when it ends.
fn java<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
    let ran = robius_android_env::with_activity(|env, activity| {
        let ran = env.with_local_frame(16, |env| {
            let context = context(env, activity)?;
            f(env, context.as_obj())
        });
        ran.map_err(|error| said(env, error))
    });
    ran.map_err(|error| error.to_string())?
}

/// The application's context, taken from the first activity and kept: it outlives every activity.
fn context(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<&'static GlobalRef> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    if let Some(kept) = KEPT.get() {
        return Ok(kept);
    }
    if activity.is_null() {
        return Err(jni::errors::Error::NullPtr("the activity"));
    }
    let application = env
        .call_method(activity, "getApplicationContext", "()Landroid/content/Context;", &[])?
        .l()?;
    let _ = KEPT.set(env.new_global_ref(application)?);
    KEPT.get().ok_or(jni::errors::Error::NullPtr("the application"))
}

/// One of the app's classes, found through the application's class loader the first time (a thread Rust attaches to
/// Java finds only Android's own classes by name) and kept.
fn class<'a>(
    env: &mut JNIEnv,
    context: &JObject,
    kept: &'a OnceLock<GlobalRef>,
    name: &str,
) -> jni::errors::Result<&'a JClass<'static>> {
    if kept.get().is_none() {
        let loader = env
            .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string(name)?;
        let found = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let _ = kept.set(env.new_global_ref(found)?);
    }
    let kept = kept.get().ok_or(jni::errors::Error::NullPtr("the class"))?;
    Ok(<&JClass>::from(kept.as_obj()))
}

fn folders<'a>(env: &mut JNIEnv, context: &JObject) -> jni::errors::Result<&'a JClass<'static>> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    class(env, context, &KEPT, FOLDERS)
}

fn bit_perfect<'a>(env: &mut JNIEnv, context: &JObject) -> jni::errors::Result<&'a JClass<'static>> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    class(env, context, &KEPT, BIT_PERFECT)
}

fn playing<'a>(env: &mut JNIEnv, context: &JObject) -> jni::errors::Result<&'a JClass<'static>> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    class(env, context, &KEPT, PLAYING)
}

/// A Java string as Rust's, its local reference freed at once: a folder of 20,000 songs hands 60,000 of them.
fn string(env: &mut JNIEnv, value: JObject) -> jni::errors::Result<String> {
    let value = JString::from(value);
    let text = String::from(env.get_string(&value)?);
    env.delete_local_ref(value)?;
    Ok(text)
}

/// A Java array of strings as Rust's, each local reference freed at once.
fn strings(env: &mut JNIEnv, array: JObject) -> jni::errors::Result<Vec<String>> {
    if array.is_null() {
        return Ok(Vec::new());
    }
    let array = JObjectArray::from(array);
    let count = env.get_array_length(&array)?;
    let mut said = Vec::with_capacity(count as usize);
    for at in 0..count {
        let item = env.get_object_array_element(&array, at)?;
        said.push(string(env, item)?);
    }
    env.delete_local_ref(array)?;
    Ok(said)
}

/// Entries as `Folders.java` gives them: four strings each (path, "1" for a folder, size, date).
fn entries(said: Vec<String>) -> Vec<Entry> {
    said.chunks_exact(4)
        .map(|entry| {
            let path = entry[0].clone();
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            let stat = Stat {
                folder: entry[1] == "1",
                size: entry[2].parse().unwrap_or(0),
                mtime: entry[3].parse().unwrap_or(0),
            };
            Entry { path, name, stat }
        })
        .collect()
}

/// What Java said, as `jackbird-core`'s error: a file that is not there is `NotFound` (the engine reads a `.meta/`
/// that is not there yet as none).
fn failed(relative: &str, said: String) -> Error {
    if said.starts_with("java.io.FileNotFoundException") {
        Error::NotFound(relative.to_owned())
    } else {
        Error::Io(said)
    }
}

/// A folder of the phone, by the `content://` address Makepad's picker gave: the whole [`Tree`], through
/// `Folders.java`.
pub struct PhoneFolder {
    address: String,
    name: String,
}

impl PhoneFolder {
    /// The folder at `address`, while the app may still reach it (its permission is kept across restarts; one given
    /// up in Android's settings is refused).
    pub fn open(address: &str) -> Result<PhoneFolder, Error> {
        let address = address.to_owned();
        let name = java(|env, context| {
            let class = folders(env, context)?;
            let tree = env.new_string(&address)?;
            let granted = env
                .call_static_method(
                    class,
                    "granted",
                    format!("{CONTEXT_STRING}Z"),
                    &[JValue::Object(context), JValue::Object(&tree)],
                )?
                .z()?;
            if !granted {
                return Ok(None);
            }
            let name = env
                .call_static_method(
                    class,
                    "name",
                    format!("{CONTEXT_STRING}Ljava/lang/String;"),
                    &[JValue::Object(context), JValue::Object(&tree)],
                )?
                .l()?;
            string(env, name).map(Some)
        })
        .map_err(Error::Io)?
        .ok_or_else(|| Error::Io(format!("{address}: the phone no longer lets the app reach it")))?;
        Ok(PhoneFolder { address, name })
    }

    /// Calls `Folders.<method>(context, address, paths…[, bytes])`, and `then` makes Rust's answer of Java's.
    fn call<R>(
        &self,
        method: &str,
        paths: &[&str],
        bytes: Option<&[u8]>,
        returns: &str,
        then: impl FnOnce(&mut JNIEnv, jni::objects::JValueOwned) -> jni::errors::Result<R>,
    ) -> Result<R, Error> {
        java(|env, context| {
            let class = folders(env, context)?;
            let mut held = vec![JObject::from(env.new_string(&self.address)?)];
            for path in paths {
                held.push(JObject::from(env.new_string(path)?));
            }
            if let Some(bytes) = bytes {
                held.push(JObject::from(env.byte_array_from_slice(bytes)?));
            }
            let mut values = vec![JValue::Object(context)];
            values.extend(held.iter().map(JValue::Object));
            let signature = format!(
                "(Landroid/content/Context;Ljava/lang/String;{}{}){returns}",
                "Ljava/lang/String;".repeat(paths.len()),
                if bytes.is_some() { "[B" } else { "" }
            );
            let answer = env.call_static_method(class, method, signature, &values)?;
            then(env, answer)
        })
        .map_err(|said| failed(paths.first().copied().unwrap_or_default(), said))
    }

    /// A method that answers with strings.
    fn said(&self, method: &str, paths: &[&str]) -> Result<Vec<String>, Error> {
        self.call(method, paths, None, "[Ljava/lang/String;", |env, answer| {
            strings(env, answer.l()?)
        })
    }

    /// A method that answers nothing.
    fn done(&self, method: &str, paths: &[&str]) -> Result<(), Error> {
        self.call(method, paths, None, "V", |_, _| Ok(()))
    }
}

impl Tree for PhoneFolder {
    fn address(&self) -> String {
        self.address.clone()
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn walk(&self) -> Result<Vec<Entry>, Error> {
        self.said("walk", &[]).map(entries)
    }

    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        self.said("list", &[relative]).map(entries)
    }

    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        let found = self.said("stat", &[relative])?;
        Ok(entries(found).into_iter().next().map(|entry| entry.stat))
    }

    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        self.call("read", &[relative], None, "[B", |env, answer| {
            let bytes = jni::objects::JByteArray::from(answer.l()?);
            let read = env.convert_byte_array(&bytes)?;
            env.delete_local_ref(bytes)?;
            Ok(read)
        })
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        self.call("write", &[relative], Some(bytes), "V", |_, _| Ok(()))
    }

    fn delete(&self, relative: &str) -> Result<(), Error> {
        self.done("delete", &[relative])
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), Error> {
        self.done("rename", &[from, to])
    }

    fn mkdir(&self, relative: &str) -> Result<(), Error> {
        self.done("mkdir", &[relative])
    }

    fn open(&self, relative: &str, write: bool) -> Result<File, Error> {
        let fd = java(|env, context| {
            let class = folders(env, context)?;
            let address = env.new_string(&self.address)?;
            let path = env.new_string(relative)?;
            env.call_static_method(
                class,
                "detachFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Z)I",
                &[
                    JValue::Object(context),
                    JValue::Object(&address),
                    JValue::Object(&path),
                    JValue::Bool(write.into()),
                ],
            )?
            .i()
        })
        .map_err(|said| failed(relative, said))?;
        jackbird_phone_fd::take(fd).map_err(|error| Error::Io(format!("{relative}: {error}")))
    }

    fn beside(&self, relative: &str) -> Result<(String, File), Error> {
        let made = self.said("detachBeside", &[relative])?;
        let Ok([path, fd]) = <[String; 2]>::try_from(made) else {
            return Err(Error::Io(format!("{relative}: no file was made beside it")));
        };
        let fd = fd
            .parse()
            .map_err(|_| Error::Io(format!("{relative}: no file was made beside it")))?;
        let file = jackbird_phone_fd::take(fd).map_err(|error| Error::Io(format!("{path}: {error}")))?;
        Ok((path, file))
    }

    fn replace(&self, from: &str, to: &str) -> Result<(), Error> {
        self.done("replace", &[from, to])
    }

    fn media(&self, relative: &str) -> Result<String, Error> {
        self.call("address", &[relative], None, "Ljava/lang/String;", |env, answer| {
            string(env, answer.l()?)
        })
    }
}

/// The document provider's costs timed on the folder `folder` of the phone's Music, at `under` in it
/// (`FolderBench.run`, which says what it finds in the log): on this thread, for as long as it takes.
pub fn bench(folder: &str, under: &str) -> Result<(), String> {
    java(|env, context| {
        static KEPT: OnceLock<GlobalRef> = OnceLock::new();
        let class = class(env, context, &KEPT, FOLDER_BENCH)?;
        let folder = env.new_string(folder)?;
        let under = env.new_string(under)?;
        env.call_static_method(
            class,
            "run",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(context), JValue::Object(&folder), JValue::Object(&under)],
        )?;
        Ok(())
    })
}

/// Android's mixer for a song of `rate` and `channels`: the USB DAC's set to the first of `samples` it offers
/// bit-perfect, or Android's own (`BitPerfect.mixerFor`). Its five strings: the sample taken ("" for none), the
/// device's name, the DAC's id ("-1": none), "1" with a DAC connected, what it offers bit-perfect.
pub fn mixer_for(rate: u32, channels: u16, samples: &[&str]) -> Result<Vec<String>, String> {
    java(|env, context| {
        let class = bit_perfect(env, context)?;
        let names = env.new_object_array(samples.len() as i32, "java/lang/String", JObject::null())?;
        for (at, sample) in samples.iter().enumerate() {
            let name = env.new_string(sample)?;
            env.set_object_array_element(&names, at as i32, name)?;
        }
        let answer = env
            .call_static_method(
                class,
                "mixerFor",
                "(Landroid/content/Context;II[Ljava/lang/String;)[Ljava/lang/String;",
                &[
                    JValue::Object(context),
                    JValue::Int(rate as i32),
                    JValue::Int(i32::from(channels)),
                    JValue::Object(&names),
                ],
            )?
            .l()?;
        strings(env, answer)
    })
}

/// A song of a phone's folder, by its `content://` address, opened for reading (`Folders.detachAddress`).
pub fn open_address(address: &str) -> Result<File, String> {
    let fd = java(|env, context| {
        let class = folders(env, context)?;
        let address = env.new_string(address)?;
        env.call_static_method(
            class,
            "detachAddress",
            "(Landroid/content/Context;Ljava/lang/String;)I",
            &[JValue::Object(context), JValue::Object(&address)],
        )?
        .i()
    })?;
    jackbird_phone_fd::take(fd).map_err(|error| format!("{address}: {error}"))
}

/// The language Android gives the app (its configuration's first locale: the phone's, or one chosen for the app
/// alone), as its code ("es").
pub fn language() -> Result<String, String> {
    java(|env, context| {
        let resources = env
            .call_method(context, "getResources", "()Landroid/content/res/Resources;", &[])?
            .l()?;
        let configuration = env
            .call_method(
                &resources,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
                &[],
            )?
            .l()?;
        let locales = env
            .call_method(&configuration, "getLocales", "()Landroid/os/LocaleList;", &[])?
            .l()?;
        let first = env
            .call_method(&locales, "get", "(I)Ljava/util/Locale;", &[JValue::Int(0)])?
            .l()?;
        if first.is_null() {
            return Ok(String::new());
        }
        let code = env
            .call_method(&first, "getLanguage", "()Ljava/lang/String;", &[])?
            .l()?;
        string(env, code)
    })
}

/// The check the app was started with (`--es jackbird.check`, base64 JSON, as the Flutter app's
/// `PlayerChannel.checkAsked` takes it: scripts/makepad-measure.mjs), as its JSON: none when none was asked, and
/// refused unless the intent's key (`jackbird.check.key`) is the one in the system property `debug.jackbird.check`,
/// which `adb`'s shell may write and an app may not.
pub fn check_asked() -> Option<Result<String, &'static str>> {
    let extras = robius_android_env::with_activity(|env, activity| {
        let read = env.with_local_frame(8, |env| -> jni::errors::Result<(String, String)> {
            if activity.is_null() {
                return Ok((String::new(), String::new()));
            }
            let intent = env
                .call_method(activity, "getIntent", "()Landroid/content/Intent;", &[])?
                .l()?;
            if intent.is_null() {
                return Ok((String::new(), String::new()));
            }
            let mut extra = |name: &str| -> jni::errors::Result<String> {
                let name = env.new_string(name)?;
                let value = env
                    .call_method(
                        &intent,
                        "getStringExtra",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?;
                if value.is_null() {
                    Ok(String::new())
                } else {
                    string(env, value)
                }
            };
            Ok((extra("jackbird.check")?, extra("jackbird.check.key")?))
        });
        read.map_err(|error| said(env, error))
    })
    .ok()?
    .ok()?;
    let (asked, key) = extras;
    if asked.is_empty() {
        return None;
    }
    let property = std::process::Command::new("/system/bin/getprop")
        .arg("debug.jackbird.check")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default();
    if key.is_empty() || key != property {
        return Some(Err("its key is not the one adb set"));
    }
    let json = jackbird_core::base64_decode(&asked).and_then(|json| String::from_utf8(json).ok());
    Some(json.ok_or("not base64 JSON"))
}

/// What the player's session shows (`Playing.show`).
pub struct Session<'a> {
    /// The channel's name, then the keys' (previous, play, pause, next).
    pub texts: [&'a str; 5],
    /// The song loaded (`root:track`); none: nothing, and the session ends.
    pub key: Option<&'a str>,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    /// Its cover's bytes; none: the one shown, for the same song.
    pub cover: Option<&'a [u8]>,
    /// Its length and where it is, in milliseconds.
    pub length: u64,
    pub position: u64,
    pub playing: bool,
}

/// Shows the song in the player's session: its notification, the lock screen's, a headset's keys. The first time,
/// with the app in sight, the service starts in the foreground.
pub fn show(session: &Session) -> Result<(), String> {
    java(|env, context| {
        let class = playing(env, context)?;
        let texts = env.new_object_array(5, "java/lang/String", JObject::null())?;
        for (at, text) in session.texts.iter().enumerate() {
            let text = env.new_string(text)?;
            env.set_object_array_element(&texts, at as i32, text)?;
        }
        let key = match session.key {
            Some(key) => JObject::from(env.new_string(key)?),
            None => JObject::null(),
        };
        let title = env.new_string(session.title)?;
        let artist = env.new_string(session.artist)?;
        let album = env.new_string(session.album)?;
        let cover = match session.cover {
            Some(bytes) => JObject::from(env.byte_array_from_slice(bytes)?),
            None => JObject::null(),
        };
        env.call_static_method(
            class,
            "show",
            "(Landroid/content/Context;[Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;\
             Ljava/lang/String;[BJJZ)V",
            &[
                JValue::Object(context),
                JValue::Object(&texts),
                JValue::Object(&key),
                JValue::Object(&title),
                JValue::Object(&artist),
                JValue::Object(&album),
                JValue::Object(&cover),
                JValue::Long(session.length as i64),
                JValue::Long(session.position as i64),
                JValue::Bool(session.playing.into()),
            ],
        )?;
        Ok(())
    })
}

/// Waits for each of the session's keys, and each change of the phone's volume, on a thread of its own, and hands it
/// to `on_event`, which runs there: in the background too, with the screen off, whether the interface draws or not.
pub fn listen(mut on_event: impl FnMut(&str) + Send + 'static) {
    std::thread::Builder::new()
        .name("jackbird-keys".into())
        .spawn(move || {
            loop {
                let event = java(|env, context| {
                    let class = playing(env, context)?;
                    let event = env
                        .call_static_method(class, "next", "()Ljava/lang/String;", &[])?
                        .l()?;
                    string(env, event)
                });
                match event {
                    Ok(event) => on_event(&event),
                    Err(error) => {
                        on_event(&format!("error: {error}"));
                        return;
                    }
                }
            }
        })
        .expect("a thread for the session's keys");
}
