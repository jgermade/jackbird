//! The app's Java (`resources/android/java/`), called from Rust: a folder of the phone (`Folders`), read and
//! written, and the notification's keys (`Playing`). Through the activity and the JavaVM Makepad keeps, which `robius-android-env`
//! hands out; no unsafe code. Java never calls Rust: a thread of Rust's waits in `Playing.next()` for each key.

use jackbird_core::{Entry, Error, Stat, Tree};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JValue};
use std::fs::File;
use std::sync::OnceLock;

const FOLDERS: &str = "es.germade.jackbird.makepad.Folders";
const PLAYING: &str = "es.germade.jackbird.makepad.Playing";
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

/// Runs `f` with Java's environment and the activity, on this thread (attached to Java for good the first time),
/// in a frame of its own whose local references are freed when it ends.
fn java<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
    let ran = robius_android_env::with_activity(|env, activity| {
        let ran = env.with_local_frame(16, |env| f(env, activity));
        ran.map_err(|error| said(env, error))
    });
    ran.map_err(|error| error.to_string())?
}

/// One of the app's classes, found through the activity's class loader the first time (a thread Rust attaches to
/// Java finds only Android's own classes by name) and kept.
fn class<'a>(
    env: &mut JNIEnv,
    activity: &JObject,
    kept: &'a OnceLock<GlobalRef>,
    name: &str,
) -> jni::errors::Result<&'a JClass<'static>> {
    if kept.get().is_none() {
        if activity.is_null() {
            return Err(jni::errors::Error::NullPtr("the activity"));
        }
        let loader = env
            .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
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

fn folders<'a>(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<&'a JClass<'static>> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    class(env, activity, &KEPT, FOLDERS)
}

fn playing<'a>(env: &mut JNIEnv, activity: &JObject) -> jni::errors::Result<&'a JClass<'static>> {
    static KEPT: OnceLock<GlobalRef> = OnceLock::new();
    class(env, activity, &KEPT, PLAYING)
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
        let name = java(|env, activity| {
            let class = folders(env, activity)?;
            let tree = env.new_string(&address)?;
            let granted = env
                .call_static_method(
                    class,
                    "granted",
                    format!("{CONTEXT_STRING}Z"),
                    &[JValue::Object(activity), JValue::Object(&tree)],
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
                    &[JValue::Object(activity), JValue::Object(&tree)],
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
        java(|env, activity| {
            let class = folders(env, activity)?;
            let mut held = vec![JObject::from(env.new_string(&self.address)?)];
            for path in paths {
                held.push(JObject::from(env.new_string(path)?));
            }
            if let Some(bytes) = bytes {
                held.push(JObject::from(env.byte_array_from_slice(bytes)?));
            }
            let mut values = vec![JValue::Object(activity)];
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
        let fd = java(|env, activity| {
            let class = folders(env, activity)?;
            let address = env.new_string(&self.address)?;
            let path = env.new_string(relative)?;
            env.call_static_method(
                class,
                "detachFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Z)I",
                &[
                    JValue::Object(activity),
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

/// The notification's texts (`locales/`): its channel's name, its title, and its keys' names (previous, play,
/// pause, next).
pub struct Notification<'a> {
    pub channel: &'a str,
    pub title: &'a str,
    pub keys: [&'a str; 4],
}

/// Starts `Playing.java` in the foreground, with the activity in sight.
pub fn notify(texts: &Notification) -> Result<(), String> {
    java(|env, activity| {
        let class = playing(env, activity)?;
        let keys = env.new_object_array(4, "java/lang/String", JObject::null())?;
        for (at, key) in texts.keys.iter().enumerate() {
            let key = env.new_string(key)?;
            env.set_object_array_element(&keys, at as i32, key)?;
        }
        let channel = env.new_string(texts.channel)?;
        let title = env.new_string(texts.title)?;
        env.call_static_method(
            class,
            "start",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V",
            &[
                JValue::Object(activity),
                JValue::Object(&channel),
                JValue::Object(&title),
                JValue::Object(&keys),
            ],
        )?;
        Ok(())
    })
}

/// Rust's answer to a key: playing or paused, which the notification and the session show.
pub fn answer(playing_now: bool) -> Result<(), String> {
    java(|env, activity| {
        let class = playing(env, activity)?;
        env.call_static_method(class, "playing", "(Z)V", &[JValue::Bool(playing_now.into())])?;
        Ok(())
    })
}

/// Waits for each key of the notification's on a thread of its own, and hands it to `on_key`, which runs there: in
/// the background too, with the screen off, whether the interface draws or not.
pub fn listen(mut on_key: impl FnMut(&str) + Send + 'static) {
    std::thread::spawn(move || {
        loop {
            let key = java(|env, activity| {
                let class = playing(env, activity)?;
                let key = env
                    .call_static_method(class, "next", "()Ljava/lang/String;", &[])?
                    .l()?;
                string(env, key)
            });
            match key {
                Ok(key) => on_key(&key),
                Err(error) => {
                    on_key(&format!("error: {error}"));
                    return;
                }
            }
        }
    });
}
