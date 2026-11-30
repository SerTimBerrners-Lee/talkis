export const GIGAAM_V4 = {
  id: "gigaam-v4-streaming",
  name: "GigaAM v4",
  model: "ai-sage/GigaAM-v4-streaming",
  legacyModel: "ai-sage/GigaAM-v4",
  descriptionKey: "models.local.gigaam-v4-streaming.description",
  downloadBytes: 251_744_015,
} as const;

export function resolveInstalledLocalSttModel(
  model: string,
  installedModels: ReadonlySet<string>,
): string | undefined {
  if (installedModels.has(model)) return model;

  if (model === GIGAAM_V4.model && installedModels.has(GIGAAM_V4.legacyModel)) {
    return GIGAAM_V4.legacyModel;
  }

  return undefined;
}
