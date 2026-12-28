import type { ReactElement } from "react";

import { useI18n } from "../../../lib/i18n";
import { IconCloud, IconCode, IconServer } from "../../../lib/icons";

export type ModelMode = "cloud" | "api" | "local";

interface RecognitionModeSelectorProps {
  active: ModelMode | null;
  visible: ModelMode;
  onView: (mode: ModelMode) => void;
  onSelect: Partial<Record<ModelMode, () => void>>;
}

export function RecognitionModeSelector({
  active,
  visible,
  onView,
  onSelect,
}: RecognitionModeSelectorProps): ReactElement {
  const { t } = useI18n();
  const options = [
    { id: "cloud", label: t("models.mode.cloud"), Icon: IconCloud },
    { id: "api", label: "API", Icon: IconCode },
    { id: "local", label: t("models.mode.local"), Icon: IconServer },
  ] as const;

  return (
    <div
      role="group"
      aria-label={t("models.modeSection.title")}
      style={{
        display: "flex",
        background: "var(--control-track)",
        borderRadius: 10,
        padding: 3,
        gap: 2,
      }}
    >
      {options.map(({ id, label, Icon }) => {
        const isVisible = visible === id;
        const select = onSelect[id];
        const inUse = active === id;

        return (
          <div
            key={id}
            style={{
              flex: 1,
              display: "flex",
              alignItems: "center",
              borderRadius: 8,
              background: isVisible ? "var(--dropdown-active)" : "transparent",
              transition: "background 0.18s ease",
              whiteSpace: "nowrap",
            }}
          >
            <button
              type="button"
              aria-pressed={isVisible}
              onClick={() => onView(id)}
              style={{
                flex: 1,
                padding: "10px 7px",
                borderRadius: 8,
                border: "none",
                background: "transparent",
                color: isVisible ? "var(--text-hi)" : "var(--text-mid)",
                fontSize: 13,
                fontWeight: isVisible ? 700 : 500,
                fontFamily: "var(--font-main)",
                cursor: "pointer",
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                gap: 6,
              }}
            >
              <Icon size={15} stroke={isVisible ? 2.2 : 1.7} />
              <span>{label}</span>
              {inUse && (
                <span
                  style={{
                    padding: "2px 7px",
                    borderRadius: "var(--radius-pill)",
                    color: "var(--success)",
                    background: "var(--success-soft)",
                    fontSize: 11,
                    fontWeight: 700,
                    lineHeight: "16px",
                  }}
                >
                  {t("models.modeCommit.active")}
                </span>
              )}
            </button>
            {isVisible && !inUse && select && (
              <button
                type="button"
                aria-label={t("models.modeCommit.selectMode", { mode: label })}
                onClick={select}
                style={{
                  marginRight: 6,
                  padding: "5px 10px",
                  borderRadius: 8,
                  border: "none",
                  background: "var(--accent)",
                  color: "var(--accent-contrast)",
                  fontSize: 12,
                  fontWeight: 700,
                  fontFamily: "var(--font-main)",
                  cursor: "pointer",
                }}
              >
                {t("models.common.select")}
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
}
