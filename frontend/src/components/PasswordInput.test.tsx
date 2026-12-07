import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { PasswordInput, generateStrongPassword } from "./PasswordInput";

afterEach(cleanup);

function Harness() {
  const [v, setV] = useState("");
  return <PasswordInput value={v} onChange={setV} />;
}

describe("generateStrongPassword", () => {
  it("memenuhi panjang minimum 12 dan komposisi karakter", () => {
    for (let i = 0; i < 50; i++) {
      const p = generateStrongPassword(8);
      expect(p.length).toBe(12);
      expect(/[A-Z]/.test(p)).toBe(true);
      expect(/[a-z]/.test(p)).toBe(true);
      expect(/[0-9]/.test(p)).toBe(true);
      expect(/[!@#$%^&*_\-+=]/.test(p)).toBe(true);
    }
  });

  it("menghasilkan nilai berbeda tiap pemanggilan", () => {
    const set = new Set(Array.from({ length: 20 }, () => generateStrongPassword(16)));
    expect(set.size).toBe(20);
  });
});

describe("PasswordInput", () => {
  it("default tersembunyi, tombol mata menampilkan lalu menyembunyikan", () => {
    render(<Harness />);
    const input = document.querySelector("input") as HTMLInputElement;
    expect(input.type).toBe("password");
    fireEvent.click(screen.getByLabelText("Tampilkan password"));
    expect(input.type).toBe("text");
    fireEvent.click(screen.getByLabelText("Sembunyikan password"));
    expect(input.type).toBe("password");
  });

  it("Generate mengisi password kuat dan otomatis menampilkannya", () => {
    render(<Harness />);
    const input = document.querySelector("input") as HTMLInputElement;
    fireEvent.click(screen.getByLabelText("Generate password kuat"));
    expect(input.value.length).toBeGreaterThanOrEqual(12);
    expect(input.type).toBe("text");
  });

  it("tombol Salin dinonaktifkan saat kosong", () => {
    render(<Harness />);
    const copy = screen.getByLabelText("Salin password") as HTMLButtonElement;
    expect(copy.disabled).toBe(true);
  });
});
