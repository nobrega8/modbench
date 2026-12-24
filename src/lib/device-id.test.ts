import { describe, expect, it } from "vitest";
import { failure, identificationText, serverIdText } from "./device-id.ts";

describe("device identification", () => {
  it("shows the FC17 bytes as text when they are text", () => {
    expect(serverIdText([0x11, 0xff, 0x53, 0x44, 0x4d, 0])).toBe(
      "ID 11 · RUN ON · SDM",
    );
    expect(serverIdText([1, 0, 0x02, 0xa0])).toBe("ID 01 · RUN OFF · 02 A0");
    expect(serverIdText([1, 0xff])).toBe("ID 01 · RUN ON");
  });

  it("puts the FC43 values on one line, without the URL", () => {
    const object = (id: number, value: string) => ({ id, name: "", value });
    expect(
      identificationText({
        conformity: 2,
        objects: [
          object(0, "Acme"),
          object(1, "M-1"),
          object(2, ""),
          object(3, "https://acme.example"),
        ],
      }),
    ).toBe("Acme · M-1");
  });

  it("tells an unsupported function from a silent device", () => {
    expect(failure("Modbus exception 0x01: illegal function")).toBe(
      "not_supported",
    );
    expect(failure("timed out after 1000 ms")).toBe("no_answer");
    expect(failure("broken pipe")).toBe("other");
  });
});
