import { useEffect, useRef, useState, type ReactElement } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { useI18n } from "../lib/i18n";
import { IconMicrophone } from "../lib/icons";
import { logError } from "../lib/logger";

export function MicrophonePermissionDialog(): ReactElement {
  const { t } = useI18n();
  const [requestId, setRequestId] = useState<number | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const dialogRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    if (!isTauri()) return;

    const listener = getCurrentWebviewWindow().listen<number | null>(
      "microphone-permission-request",
      ({ payload }) => setRequestId(payload),
    );
    void listener.catch((error: unknown) => {
      void logError("PERMISSIONS", String(error));
    });

    return () => {
      void listener.then((unlisten) => unlisten(), () => undefined);
    };
  }, []);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (requestId !== null && !dialog.open) {
      dialog.showModal();
    } else if (requestId === null && dialog.open) {
      dialog.close();
    }
  }, [requestId]);

  async function answer(allow: boolean): Promise<void> {
    if (requestId === null || submitting) return;
    setSubmitting(true);

    try {
      await invoke("decide_microphone_request", { id: requestId, allow });
      setRequestId((current) => (current === requestId ? null : current));
    } catch (error) {
      void logError("PERMISSIONS", String(error));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <dialog
      ref={dialogRef}
      className="microphone-permission-dialog"
      aria-labelledby="microphone-permission-title"
      aria-describedby="microphone-permission-description"
      onCancel={(event) => {
        event.preventDefault();
        void answer(false);
      }}
    >
      <div className="microphone-permission-icon" aria-hidden="true">
        <IconMicrophone size={21} stroke={1.8} />
      </div>
      <h2 id="microphone-permission-title">
        {t("permission.micDialog.title")}
      </h2>
      <p id="microphone-permission-description">
        {t("permission.micDialog.description")}
      </p>
      <div className="microphone-permission-actions">
        <button
          type="button"
          className="btn"
          disabled={submitting}
          onClick={() => void answer(false)}
        >
          {t("permission.micDialog.later")}
        </button>
        <button
          type="button"
          className="btn btn-primary"
          disabled={submitting}
          onClick={() => void answer(true)}
        >
          {t("permission.action.allow")}
        </button>
      </div>
    </dialog>
  );
}
