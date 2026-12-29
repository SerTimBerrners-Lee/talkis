import { expect, test } from "bun:test";

import { keyReports } from "./ets/Keyboard";

test("the connection probe produces only five number keys", () => {
  expect(keyReports("12345", true).map(key => Array.from(key))).toEqual(
    [30, 31, 32, 33, 34].map(code => [0, 0, code, 0, 0, 0, 0, 0]),
  );
});

test("Russian physical keyboard positions include shifted punctuation", () => {
  expect(keyReports("Привет, ёж.", true).map(key => [key[0], key[2]])).toEqual([
    [2, 10], [0, 11], [0, 5], [0, 7], [0, 23], [0, 17],
    [2, 56], [0, 44], [0, 53], [0, 51], [0, 56],
  ]);
  expect(keyReports("Да?", true)[2][2]).toBe(36);
});

test("rejects wrong layout, unsupported characters and control keys up front", () => {
  for (const text of ["", "Привет\n", "абв\t", "аb", "a", "😀", "ы".repeat(257)]) {
    expect(() => keyReports(text, true)).toThrow();
  }
  expect(() => keyReports("Д", false)).toThrow();
  expect(keyReports("Hi!", false).map(key => key[2])).toEqual([11, 12, 30]);
});
