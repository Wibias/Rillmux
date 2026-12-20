import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { AuthBar } from "./AuthBar";
import { PlayerSetupHelp, StreamlinkSetupHelp } from "./SetupHelp";
import type { DoctorReport } from "../lib/doctor";
import { useAuthStore } from "../lib/auth/store";
import { useSettingsStore } from "../lib/settings/store";
import { isTauri } from "../lib/tauri";
import { getDoctorReport } from "../lib/getDoctorReport";
import { normalizeAppVersion } from "../lib/updater/prompt";
import "./OnboardingWizard.css";

const STEPS = 4;

export function OnboardingWizard() {
  const { t } = useTranslation(["onboarding", "common"]);
  const navigate = useNavigate();
  const hydrated = useSettingsStore((s) => s.hydrated);
  const onboardingDone = useSettingsStore((s) => s.settings.gui.onboardingDone);
  const setSettings = useSettingsStore((s) => s.setSettings);
  const settings = useSettingsStore((s) => s.settings);
  const session = useAuthStore((s) => s.session);
  const [step, setStep] = useState(0);
  const [report, setReport] = useState<DoctorReport | null>(null);
  const [checking, setChecking] = useState(false);

  const open = hydrated && isTauri() && !onboardingDone;

  const refresh = useCallback(() => {
    if (!isTauri()) return;
    setChecking(true);
    getDoctorReport()
      .then(setReport)
      .catch(() => setReport(null))
      .finally(() => setChecking(false));
  }, []);

  useEffect(() => {
    if (open) refresh();
  }, [open, refresh]);

  const finish = async () => {
    let seenVersion = settings.gui.lastSeenChangelogVersion;
    if (isTauri()) {
      try {
        const { getVersion } = await import("@tauri-apps/api/app");
        seenVersion = normalizeAppVersion(await getVersion()) || seenVersion;
      } catch {
        seenVersion =
          normalizeAppVersion(import.meta.env.VITE_APP_VERSION) || seenVersion;
      }
    }
    setSettings({
      gui: {
        ...settings.gui,
        onboardingDone: true,
        lastSeenChangelogVersion: seenVersion,
      },
    });
  };

  const finishAndOpenConnections = async () => {
    await finish();
    navigate("/about#connections");
  };

  if (!open) return null;

  return (
    <dialog
      className="onboarding"
      open
      aria-labelledby="onboarding-title"
    >
      <div className="onboarding__panel">
        <header className="onboarding__header">
          <div>
            <p className="muted onboarding__step">
              {t("onboarding:stepOf", { current: step + 1, total: STEPS })}
            </p>
            <h2 id="onboarding-title">{t("onboarding:title")}</h2>
            <p className="muted">{t("onboarding:lede")}</p>
          </div>
        </header>

        <div className="onboarding__body">
          {step === 0 ? (
            <section>
              <h3>{t("onboarding:stepStreamlink")}</h3>
              <StreamlinkSetupHelp
                status={report?.streamlink}
                onRecheck={refresh}
                checking={checking}
              />
            </section>
          ) : null}
          {step === 1 ? (
            <section>
              <h3>{t("onboarding:stepPlayer")}</h3>
              <PlayerSetupHelp
                status={report?.mpv}
                onRecheck={refresh}
                checking={checking}
              />
            </section>
          ) : null}
          {step === 2 ? (
            <section>
              <h3>{t("onboarding:stepLogin")}</h3>
              <p className="muted">{t("onboarding:loginBody")}</p>
              {session?.loggedIn ? (
                <p>
                  {t("onboarding:loginDone", {
                    name: session.displayName ?? session.login ?? "?",
                  })}
                </p>
              ) : (
                <AuthBar />
              )}
              <label className="settings__row settings__row--check">
                <input
                  type="checkbox"
                  checked={settings.sentryEnabled}
                  onChange={(e) =>
                    setSettings({ sentryEnabled: e.target.checked })
                  }
                />
                <span className="settings__check-text">
                  {t("onboarding:sentryOptIn")}
                </span>
              </label>
            </section>
          ) : null}
          {step === 3 ? (
            <section>
              <h3>{t("onboarding:stepConnections")}</h3>
              <p className="muted">{t("onboarding:connectionsBody")}</p>
              <AuthBar />
            </section>
          ) : null}
        </div>

        <footer className="onboarding__footer">
          <button
            type="button"
            className="button-secondary"
            onClick={() => void finish()}
          >
            {t("onboarding:skip")}
          </button>
          <div className="onboarding__nav">
            {step > 0 ? (
              <button
                type="button"
                className="button-secondary"
                onClick={() => setStep((s) => s - 1)}
              >
                {t("onboarding:back")}
              </button>
            ) : null}
            {step < STEPS - 1 ? (
              <button type="button" onClick={() => setStep((s) => s + 1)}>
                {t("onboarding:next")}
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void finishAndOpenConnections()}
              >
                {t("onboarding:openConnections")}
              </button>
            )}
          </div>
        </footer>
      </div>
    </dialog>
  );
}
