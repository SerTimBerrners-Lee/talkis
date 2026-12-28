interface ChatLine {
  role: "user" | "assistant";
  text: string;
}

export interface ChatTurn {
  role: ChatLine["role"];
  content: string;
}

const ASSISTANT_PREFIX = /^(?:модель|ассистент|assistant)\s*:\s*/i;
const USER_PREFIX = /^(?:пользователь|user)\s*:\s*/i;

// Strip only the model's leading control blocks. Examples inside an answer
// and literal tags in a user's message must survive.
export function cleanChatReply(raw: string, question: string): string {
  let text = raw.trim();
  while (/^<think\b[^>]*>/i.test(text)) {
    const end = /<\/think\s*>/i.exec(text);
    if (!end) return "";

    text = text.slice(end.index + end[0].length).trimStart();
  }

  // Older prompts sometimes came back as a copy of the last dialogue turn.
  const candidate = text.replace(/^Диалог:\s*/i, "");
  const input = question.trim();
  if (input && USER_PREFIX.test(candidate)) {
    const echo = candidate.replace(USER_PREFIX, "");
    if (echo === input) return "";
    if (echo.startsWith(input)) {
      const rest = echo.slice(input.length);
      if (/^\s*\n/.test(rest) && ASSISTANT_PREFIX.test(rest.trimStart())) {
        text = rest.trimStart();
      }
    }
  }

  return text.replace(ASSISTANT_PREFIX, "").trim();
}

// Keep complete exchanges only. Never turn an old unanswered question into
// the current request or pass a previous model's private scratchpad back in.
export function previousChatTurns(
  messages: readonly ChatLine[],
  remainingChars: number,
): ChatTurn[] {
  const turns: ChatTurn[] = [];
  for (let i = messages.length - 1; i > 0 && turns.length < 10; i--) {
    const reply = messages[i];
    const request = messages[i - 1];
    if (reply.role !== "assistant" || request.role !== "user") continue;

    const content = cleanChatReply(reply.text, request.text);
    if (!content) continue;

    remainingChars -= request.text.length + content.length;
    if (remainingChars < 0) break;
    turns.unshift(
      { role: "user", content: request.text },
      { role: "assistant", content },
    );
    i--;
  }

  return turns;
}
