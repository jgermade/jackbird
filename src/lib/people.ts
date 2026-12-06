// The people of an instance and how they get in (S3), for owners and admins:
// the people (added with a name and a role; with sign-in on, invited by
// email), the log of changes, SMTP, and for owners the instance's address,
// the home network, and turning sign-in on (by a code sent to their own
// address) and off. The service decides what each role may; this only asks.
// Shown as tabs of the server's details (views/server-details.html, views/people-panels.html). See
// RECORD/2026-08-11.musikmatch-rust-migration.WIP.md (2026-11-09, 10:45 to 11:57).
//
// P5, step 2 (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md): the panel is the engine's
// (crates/ui-engine/src/library/people.rs), which asks the server through the `service` effect
// lib/account.ts runs, and follows the scrub and the export while they run. Its `people` patches
// fill the store below; only the tab shown is the page's.

import { $reactive } from "jq79";
import type { Role } from "../helpers/roles";
import type { Me } from "./account";
import { preferences } from "./preferences";
import { act, job, onPeople } from "./ui-engine/library";
import type { Backups, Change, InstanceSettings, PeopleAct, SmtpShown, TrashedSong } from "./ui-engine/library-wire";
import { say } from "./ui-engine/index";

export type { Backups, Change, SmtpShown, TrashedSong };
export type Settings = InstanceSettings;
export type PeopleTab = "people" | "signin" | "log" | "trash" | "backups";

export const people = $reactive({
  /** Whether the server's details show it (its jobs are followed only then). */
  open: false,
  /** The tab shown: the page's own. */
  tab: "people" as PeopleTab,
  list: [] as Me[],
  log: [] as Change[],
  smtp: null as SmtpShown | null,
  settings: null as Settings | null,
  busy: false,
  error: "",
  notice: "",
  /** The library's trash (F4). */
  trash: [] as TrashedSong[],
  /** Its snapshots, scrub and export (F4). */
  backups: null as Backups | null,
  /** Turning sign-in on: the address the code went to, once it was sent. */
  setupEmail: "",
  setupAsked: false
});

onPeople((view) => {
  const { error, notice, ...rest } = view;
  Object.assign(people, rest, { error: error ? say(error) : "", notice: notice ? say(notice) : "" });
});

const tell = (what: PeopleAct): void => act({ type: "people", act: what });
/** An act whose request is waited for: whether it went through. */
const settle = async (what: PeopleAct): Promise<boolean> => (await job((id) => ({ type: "people", act: what, job: id }))).ok;

/** Shows it, loading what an owner or admin sees (the settings: owners). */
export const showPeople = (): void => tell({ type: "show" });

/** No longer shown: its jobs stop being followed. */
export const hidePeople = (): void => tell({ type: "hide" });

export const loadPeople = (): void => tell({ type: "loadPeople" });

export const loadLog = (): void => tell({ type: "loadLog" });

/** Adds someone: a profile with sign-in off, an invitation by email with it on. */
export const addPerson = (name: string, email: string, role: Role): Promise<boolean> =>
  settle({ type: "addPerson", name, email, role, lang: preferences.language });

/** Changes someone's name, address, role or quota (bytes; null: none). */
export const updatePerson = (id: number, change: { name?: string; email?: string; role?: Role; quota?: number | null }): Promise<boolean> =>
  settle({ type: "updatePerson", id, ...change, lang: preferences.language });

export const removePerson = (id: number): Promise<boolean> => settle({ type: "removePerson", id });

export type SmtpForm = { host: string; port: number; security: string; username: string; password: string; from: string };

/** Saves SMTP; an empty password keeps the one there is. */
export const saveSmtp = (form: SmtpForm): Promise<boolean> => settle({ type: "saveSmtp", ...form });

export const testSmtp = (to: string): Promise<boolean> => settle({ type: "testSmtp", to });

/** Saves the instance's address, or whether the home network reaches it. */
export const saveSettings = (change: { address?: string; network?: boolean }): Promise<boolean> => settle({ type: "saveSettings", ...change });

/** Turning sign-in on, first step: a code to the owner's own address. */
export const sendSetupCode = (email: string): Promise<boolean> => settle({ type: "sendSetupCode", email, lang: preferences.language });

/** Turning sign-in on, second step: the code typed back. Sessions end, so the page starts again. */
export const confirmSetupCode = (code: string): Promise<boolean> => settle({ type: "confirmSetupCode", code, lang: preferences.language });

export const cancelSetup = (): void => tell({ type: "cancelSetup" });

/** Turns sign-in off: people are profiles again, and it answers on the machine only. */
export const signinOff = (): Promise<boolean> => settle({ type: "signinOff" });

// ─── The library's safety (F4) ───────────────────────────────────────────────

export const loadTrash = (): void => tell({ type: "loadTrash" });

export const restoreSong = (id: number): Promise<boolean> => settle({ type: "restoreSong", id });

export const emptyTrash = (): Promise<boolean> => settle({ type: "emptyTrash" });

export const loadBackups = (): void => tell({ type: "loadBackups" });

export const takeSnapshot = (): Promise<boolean> => settle({ type: "takeSnapshot" });

/** Checks the library for damage; the engine follows it while it runs. */
export const startScrub = (): Promise<boolean> => settle({ type: "startScrub" });

/** Copies the library to a folder of the machine; the engine follows it while it runs. */
export const exportLibrary = (path: string): Promise<boolean> => settle({ type: "exportLibrary", path });
