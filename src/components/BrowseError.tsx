import { useTranslation } from "react-i18next";

type BrowseErrorProps = {
  message: string;
  onRetry: () => void;
  busy?: boolean;
};

/** Helix may reject with a string. Keep feedback local to the failed request. */
export function BrowseError({ message, onRetry, busy }: BrowseErrorProps) {
  const { t } = useTranslation("common");
  return (
    <div className="browse-error" role="alert">
      <span>{message}</span>
      <button type="button" className="button-secondary" disabled={busy} onClick={onRetry}>
        {busy ? t("loading") : t("retry")}
      </button>
    </div>
  );
}
