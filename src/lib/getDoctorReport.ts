import type { DoctorReport } from "./doctor";
import { useSettingsStore } from "./settings/store";
import { invoke } from "./tauri";

export function getDoctorReport() {
  const { source, customPath } = useSettingsStore.getState().settings.streamlink;
  return invoke<DoctorReport>("get_doctor_report", {
    streamlinkSource: source,
    streamlinkCustomPath: customPath,
  });
}
