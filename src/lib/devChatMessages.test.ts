import { describe, expect, it } from "bun:test";

import { cleanChatReply, previousChatTurns } from "./devChatMessages";

describe("chat answers", () => {
  it("hides QVikhr control blocks without removing the reply", () => {
    expect(cleanChatReply("<think>\n\n</think>\n\nПривет! Чем помочь?", "Привет"))
      .toBe("Привет! Чем помочь?");
    expect(cleanChatReply(" <THINK>draft</THINK>\n<think></think>\nОтвет", "Вопрос"))
      .toBe("Ответ");
    expect(cleanChatReply("<think>partial", "Вопрос")).toBe("");
  });

  it("drops only the exact labelled echo, including from older conversations", () => {
    expect(cleanChatReply("<think>\n\n</think>\n\nПользователь: Привет", "Привет"))
      .toBe("");
    expect(cleanChatReply("Диалог:\nПользователь: Привет\nМодель: Привет!", "Привет"))
      .toBe("Привет!");
    expect(cleanChatReply("Пользователь: Анна", "Привет")).toBe("Пользователь: Анна");
    expect(cleanChatReply("Привет", "Привет")).toBe("Привет");
    expect(cleanChatReply("Пример <think>тега</think>", "Пример")).toBe("Пример <think>тега</think>");
  });

  it("preserves user text and sends only complete previous exchanges", () => {
    const history = [
      { role: "user", text: "Привет" },
      { role: "assistant", text: "<think></think>\nПользователь: Привет" },
      { role: "user", text: "Повтори <think>" },
      { role: "assistant", text: "<think>draft</think>\nГотово" },
      { role: "user", text: "Без ответа" },
    ] as const;
    expect(previousChatTurns(history, 6000)).toEqual([
      { role: "user", content: "Повтори <think>" },
      { role: "assistant", content: "Готово" },
    ]);
    expect(previousChatTurns(history, 10)).toEqual([]);
    expect(history[1].text).toContain("Пользователь");
  });

  it("limits the context to the most recent exchanges, keeping the original order", () => {
    const history = Array.from({ length: 7 }, (_, i) => [
      { role: "user", text: "q" + i },
      { role: "assistant", text: "a" + i },
    ] as const).flat();

    const turns = previousChatTurns(history, 6000);
    expect(turns).toHaveLength(10);
    expect(turns[0].content).toBe("q2");
    expect(turns[9].content).toBe("a6");
  });
});
