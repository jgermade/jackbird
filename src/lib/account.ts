// Who is using the service (S3): the state it starts from (sign-in on or off, the profiles to pick,
// the person in), signing in by a code sent by email or with a passkey, picking a profile on an open
// instance with several people, and one's own account (name, sessions, passkeys, keys). With no
// service behind the page (the browser's own folders, the desktop app's own backend) there are no
// people and everything is allowed. The views are views/signin-dialog.html and the preferences'
// "Account". See RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (2026-11-09, 10:45 to 11:57).
//
// P5, step 1 (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the account is the engine's
// (crates/ui-engine/src/library/account.rs). Its `account` patches fill the store below; what this
// module keeps is the engine's effects run with the page's own means: a server's API through its
// client (lib/sources/service.ts, which holds the session's token), and a passkey's ceremony
// through the browser's `navigator.credentials`. In the desktop app a server with an address is
// asked by the app itself (P5 step 5: crates/ui-engine-host/src/service.rs), the tokens kept in
// both (lib/ui-engine/library.ts); only the page's own origin and the passkeys come here.

import { $reactive } from "jq79";
import { creationOptions, credentialJson, passkeyProblem, requestOptions, type BrowserCredential } from "../helpers/passkeys";
import { atLeast, type Role } from "../helpers/roles";
import { isDesktop, isService } from "./platform";
import { preferences } from "./preferences";
import { TagError } from "./tags/error";
import { currentServer, homeServer, onUnauthorized, post, serviceAt, useServer, type ServiceClient } from "./sources/service";
import { act, job, onAccount, onService } from "./ui-engine/library";
import type { AccountAct, AccountView, KeyInfo, LibraryOutcome, Me, Profile, SessionInfo } from "./ui-engine/library-wire";
import { say } from "./ui-engine/index";

export type { Me, Profile, SessionInfo };
export type PasskeyInfo = KeyInfo;
/** A key another app signs in with. */
export type AppKey = KeyInfo;

/** The engine's account, as the views read it (its error said). */
export const account = $reactive({
  /** Whether the page works through the service, which has people. */
  active: false,
  signin: false,
  me: null as Me | null,
  profiles: null as Profile[] | null,
  smtp: false,
  address: "",
  /** Whether the sign-in dialog (or the profiles) is shown. */
  needed: false,
  step: "email" as "email" | "code",
  email: "",
  busy: false,
  error: "",
  sessions: [] as SessionInfo[],
  passkeys: [] as PasskeyInfo[],
  /** Keys for other apps (OpenSubsonic, E6's spike), and the one just made, shown once. */
  keys: [] as AppKey[],
  newKey: "",
  /** The new address a code was sent to, while it is typed (empty: none). */
  newEmail: ""
});

/** Whether the person may do what `role` may: always, with no service behind the page. */
export function can(role: Role): boolean {
  return !account.active || atLeast(account.me?.role, role);
}

/** Whether this browser can use passkeys here: they need a secure context (HTTPS, or localhost). */
export function passkeysHere(): boolean {
  return typeof window !== "undefined" && window.isSecureContext && "PublicKeyCredential" in window && !isDesktop;
}

const message = (error: unknown): string => (error instanceof Error ? error.message : String(error));

/** Who waits for someone to be in (or for the sign-in to be given up). */
let signedIn: ((done: boolean) => void) | null = null;

function resolveSignIn(done: boolean): void {
  signedIn?.(done);
  signedIn = null;
}

onAccount(
  (view: AccountView) => {
    const { error, loading: _, ...rest } = view;
    Object.assign(account, rest, { error: error ? say(error) : "" });
    if (view.me) resolveSignIn(true);
  },
  (done) => {
    resolveSignIn(done);
    // Given up: the account goes back to the home server.
    if (!done) void followServer(null);
  }
);

/** A server's API, through its client; a passkey, through the browser. */
onService(async (effect): Promise<LibraryOutcome> => {
  if (effect.type === "passkey") return ceremony(effect.create, effect.options);
  if (effect.delayMs > 0) await new Promise((resolve) => setTimeout(resolve, effect.delayMs));
  const client = serviceAt(effect.server);
  const signs = effect.token === "ask";
  const body = signs ? { ...(effect.body as object), token: client.usesToken } : effect.body;
  try {
    const json = await client.json<unknown>(effect.path, body === null || body === undefined ? undefined : post(body));
    const keeps = signs || (effect.token === "keep" && client.usesToken);
    const token = keeps ? (json as { token?: string | null } | null)?.token : null;
    if (token) client.setToken(token);
    return { type: "answered", json: json ?? null };
  } catch (error) {
    return { type: "failed", code: error instanceof TagError ? error.code : "io", message: message(error) };
  } finally {
    if (effect.token === "forget") client.setToken(null);
  }
});

async function ceremony(create: boolean, options: { publicKey: Record<string, unknown> & { challenge: string } }): Promise<LibraryOutcome> {
  try {
    const credential = create
      ? await navigator.credentials.create({ publicKey: creationOptions(options) } as unknown as CredentialCreationOptions)
      : await navigator.credentials.get({ publicKey: requestOptions(options) } as unknown as CredentialRequestOptions);
    if (!credential) return { type: "failed", code: "cancelled", message: "" };
    return { type: "credential", credential: credentialJson(credential as unknown as BrowserCredential) };
  } catch (error) {
    const problem = passkeyProblem(error);
    return problem ? { type: "failed", code: "passkey", message: problem } : { type: "failed", code: "cancelled", message: "" };
  }
}

const tell = (what: AccountAct): void => act({ type: "account", act: what });
/** An act whose requests are waited for. */
const settle = (what: AccountAct): Promise<unknown> => job((id) => ({ type: "account", act: what, job: id }));

/** Resolves once someone is in on the server spoken to now (true), or the sign-in is given up (false). */
export function whenSignedIn(): Promise<boolean> {
  if (account.me) return Promise.resolve(true);
  resolveSignIn(false);
  return new Promise((resolve) => {
    signedIn = resolve;
  });
}

/**
 * Gives up signing in to a server the person added (E6b-D11): the account goes back to the home
 * server. The home server's own sign-in cannot be given up: the library waits behind it.
 */
export function cancelSignIn(): void {
  tell({ type: "cancelSignIn" });
}

/** Asks to sign in on the server spoken to now, if no one is in there (after `followServer`'s `quiet`). */
export function askSignIn(): void {
  tell({ type: "askSignIn" });
}

/**
 * Finds out who is using the service, and resolves once someone is: at once with no service, or
 * with one person and sign-in off; after signing in or picking a profile otherwise.
 */
export async function startAccount(): Promise<void> {
  const served = isDesktop ? await (await import("./desktop-service")).desktopUsesService() : await isService();
  if (!served) return;
  // Another server's refusal is its roots' own error, not the account's (E6b-D11): the engine tells.
  onUnauthorized((_code, client) => tell({ type: "unauthorized", server: client.address }));
  const waited = whenSignedIn();
  await settle({ type: "start", home: homeServer().address });
  await waited;
}

/**
 * Speaks to the server of the root in front (E6b-D11): its sign-in, its profiles and its people; for
 * a root that is on no server (the browser's or the device's own folders), the home server, if
 * there is one. Asks to sign in there if its session is gone, unless `quiet`: then the caller asks,
 * once it has done what comes first (a server added with an email asks its code before the dialog
 * shows, which would otherwise show the email's step for a moment: lib/adding.ts `addServer`).
 */
export async function followServer(client: ServiceClient | null | undefined, { quiet = false } = {}): Promise<void> {
  const next = client ?? homeServer();
  if (next === currentServer()) return;
  useServer(next);
  await settle({ type: "followServer", server: client ? client.address : null, quiet });
}

/** Picks who is listening, on an open instance with several people. */
export const pickProfile = (id: number): Promise<unknown> => settle({ type: "pickProfile", id });

/** Asks for a code at an address; the code is then typed in. */
export const askCode = (email: string): Promise<unknown> => settle({ type: "askCode", email, lang: preferences.language });

/** Types the code sent by email. */
export const checkCode = (code: string): Promise<unknown> => settle({ type: "checkCode", code });

/** Back to the address, for another one or a new code. */
export const otherAddress = (): void => tell({ type: "otherAddress" });

/** Signs in with a passkey, with no address first. */
export const passkeySignIn = (): Promise<unknown> => settle({ type: "passkeySignIn" });

/** Signs out (or, open, stops being this profile): the page starts again. */
export const signOut = (): void => tell({ type: "signOut" });

/** One's own sessions, passkeys and keys, for "Account". */
export const loadMine = (): void => tell({ type: "loadMine" });

/** Changes one's own name. */
export const renameMe = (name: string): Promise<unknown> => settle({ type: "renameMe", name });

/** Changes one's own address: at once when open; with sign-in on, a code goes to it first (`account.newEmail`). */
export const changeEmail = (email: string): Promise<unknown> => settle({ type: "changeEmail", email, lang: preferences.language });

/** The code sent to one's new address, typed: it is one's own then. */
export const checkEmailCode = (code: string): Promise<unknown> => settle({ type: "checkEmailCode", code });

/** The new address given up. */
export const keepEmail = (): Promise<unknown> => settle({ type: "keepEmail" });

/** Ends one of one's sessions (another device). */
export const endSession = (id: number): Promise<unknown> => settle({ type: "endSession", id });

/** Adds a passkey on this device. */
export const addPasskey = (name: string): Promise<unknown> => settle({ type: "addPasskey", name });

/** Renames one of one's passkeys. */
export const renamePasskey = (id: number, name: string): Promise<unknown> => settle({ type: "renamePasskey", id, name });

/** Removes one of one's passkeys. */
export const removePasskey = (id: number): Promise<unknown> => settle({ type: "removePasskey", id });

/** Makes a key for another app (an OpenSubsonic app on a phone); it is shown once. */
export const addKey = (name: string): Promise<unknown> => settle({ type: "addKey", name });

/** Removes a key for another app. */
export const removeKey = (id: number): Promise<unknown> => settle({ type: "removeKey", id });
