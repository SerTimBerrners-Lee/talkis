import { describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";

import { RecognitionModeSelector, type ModelMode } from "./RecognitionModeSelector";

function renderModes(active: ModelMode | null, visible: ModelMode, cloudAvailable = true): string {
  const select = (): void => {};

  return renderToStaticMarkup(
    <RecognitionModeSelector
      active={active}
      visible={visible}
      onView={select}
      onSelect={{ api: select, local: select, cloud: cloudAvailable ? select : undefined }}
    />,
  );
}

describe("recognition mode selector", () => {
  test.each([
    ["cloud", "Облако"],
    ["api", "API"],
    ["local", "Локально"],
  ] as const)("marks only the active %s mode", (mode, label) => {
    const markup = renderModes(mode, mode);

    expect(markup.split("Используется")).toHaveLength(2);
    expect(markup.replace(/<[^>]+>/g, "")).toContain(label + "Используется");
    expect(markup).not.toContain("Выбрать");
  });

  test("keeps the local status while previewing API settings", () => {
    const markup = renderModes("local", "api");

    expect(markup.replace(/<[^>]+>/g, "")).toContain("ЛокальноИспользуется");
    expect(markup).toContain('aria-label="Выбрать режим «API»"');
  });

  test("does not mark another mode or offer to activate unavailable cloud", () => {
    const markup = renderModes(null, "cloud", false);

    expect(markup).not.toContain("Используется");
    expect(markup).not.toContain("Выбрать");
  });
});
