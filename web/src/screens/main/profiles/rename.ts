import { askText } from "../../../lib/ui";

/** Rename the profile: Profiles' question, and Devices' too (null: cancelled). */
export function askProfileName(was: string): Promise<string | null> {
  return askText({ title: "Rename the profile", label: "Its name", text: was, verb: "Rename" });
}
