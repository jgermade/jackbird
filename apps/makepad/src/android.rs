//! The app's Java (`resources/android/java/`), called from Rust: a folder of the phone (`Folders`) and the
//! notification's keys (`Playing`). Through the activity and the JavaVM Makepad keeps, which `robius-android-env`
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

/// A folder of the phone, by the `content://` address Makepad's picker gave: [`Tree`]'s reading side, through
/// `Folders.java`. Its writing side, and a song's address for a player, come with M2.
pub struct PhoneFolder {
    address: String,
}

impl PhoneFolder {
    pub fn new(address: String) -> Self {
        PhoneFolder { address }
    }

    fn not_yet(&self, what: &str) -> Error {
        Error::Io(format!("{what}: a phone's folder is only read, until M2"))
    }
}

impl Tree for PhoneFolder {
    fn address(&self) -> String {
        self.address.clone()
    }

    fn name(&self) -> String {
        java(|env, activity| {
            let class = folders(env, activity)?;
            let address = env.new_string(&self.address)?;
            let name = env
                .call_static_method(
                    class,
                    "name",
                    format!("{CONTEXT_STRING}Ljava/lang/String;"),
                    &[JValue::Object(activity), JValue::Object(&address)],
                )?
                .l()?;
            string(env, name)
        })
        .unwrap_or_default()
    }

    fn walk(&self) -> Result<Vec<Entry>, Error> {
        java(|env, activity| {
            let class = folders(env, activity)?;
            let address = env.new_string(&self.address)?;
            let found = env
                .call_static_method(
                    class,
                    "walk",
                    format!("{CONTEXT_STRING}[Ljava/lang/String;"),
                    &[JValue::Object(activity), JValue::Object(&address)],
                )?
                .l()?;
            let found = JObjectArray::from(found);
            let count = env.get_array_length(&found)?;
            let mut said = Vec::with_capacity(count as usize);
            for at in 0..count {
                let item = env.get_object_array_element(&found, at)?;
                said.push(string(env, item)?);
            }
            Ok(said)
        })
        .map_err(Error::Io)
        .map(|said| {
            said.chunks_exact(3)
                .map(|file| {
                    let path = file[0].clone();
                    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                    let stat = Stat {
                        folder: false,
                        size: file[1].parse().unwrap_or(0),
                        mtime: file[2].parse().unwrap_or(0),
                    };
                    Entry { path, name, stat }
                })
                .collect()
        })
    }

    fn list(&self, relative: &str) -> Result<Vec<Entry>, Error> {
        Err(self.not_yet(relative))
    }

    fn stat(&self, relative: &str) -> Result<Option<Stat>, Error> {
        Err(self.not_yet(relative))
    }

    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        Err(self.not_yet(relative))
    }

    fn write(&self, relative: &str, _bytes: &[u8]) -> Result<(), Error> {
        Err(self.not_yet(relative))
    }

    fn delete(&self, relative: &str) -> Result<(), Error> {
        Err(self.not_yet(relative))
    }

    fn rename(&self, from: &str, _to: &str) -> Result<(), Error> {
        Err(self.not_yet(from))
    }

    fn mkdir(&self, relative: &str) -> Result<(), Error> {
        Err(self.not_yet(relative))
    }

    fn open(&self, relative: &str, write: bool) -> Result<File, Error> {
        if write {
            return Err(self.not_yet(relative));
        }
        let fd = java(|env, activity| {
            let class = folders(env, activity)?;
            let address = env.new_string(&self.address)?;
            let path = env.new_string(relative)?;
            env.call_static_method(
                class,
                "detachFile",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)I",
                &[
                    JValue::Object(activity),
                    JValue::Object(&address),
                    JValue::Object(&path),
                ],
            )?
            .i()
        })
        .map_err(Error::Io)?;
        jackbird_phone_fd::take(fd).map_err(|error| Error::Io(format!("{relative}: {error}")))
    }

    fn beside(&self, relative: &str) -> Result<(String, File), Error> {
        Err(self.not_yet(relative))
    }

    fn replace(&self, from: &str, _to: &str) -> Result<(), Error> {
        Err(self.not_yet(from))
    }

    fn media(&self, relative: &str) -> Result<String, Error> {
        Err(self.not_yet(relative))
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
