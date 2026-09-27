import type { VersionIndex } from "./App";

/** Absent management metadata means normal visibility, including legacy records. */
export function versionIsVisible(version: Pick<VersionIndex, "visibility">) {
  return !version.visibility || version.visibility === "visible";
}
