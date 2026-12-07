import { Check, Copy, Eye, EyeOff, Wand2 } from "lucide-react";
import { useEffect, useState } from "react";

const UPPER = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const LOWER = "abcdefghijkmnopqrstuvwxyz";
const DIGITS = "23456789";
const SYMBOLS = "!@#$%^&*_-+=";
const ALL_CHARS = UPPER + LOWER + DIGITS + SYMBOLS;

function randomIndex(max: number): number {
  const buf = new Uint32Array(1);
  const limit = Math.floor(0x1_0000_0000 / max) * max;
  let val = 0;
  do {
    window.crypto.getRandomValues(buf);
    val = buf[0];
  } while (val >= limit);
  return val % max;
}

export function generateStrongPassword(length = 16): string {
  const len = Math.max(12, length);
  const chars = [
    UPPER[randomIndex(UPPER.length)],
    LOWER[randomIndex(LOWER.length)],
    DIGITS[randomIndex(DIGITS.length)],
    SYMBOLS[randomIndex(SYMBOLS.length)],
  ];
  while (chars.length < len) {
    chars.push(ALL_CHARS[randomIndex(ALL_CHARS.length)]);
  }
  for (let i = chars.length - 1; i > 0; i--) {
    const j = randomIndex(i + 1);
    const tmp = chars[i];
    chars[i] = chars[j];
    chars[j] = tmp;
  }
  return chars.join("");
}

export function PasswordInput({
  value,
  onChange,
  placeholder,
  required,
  minLength,
  disabled,
  allowGenerate = true,
  generateLength = 16,
  onCopied,
}: {
  value: string;
  onChange: (val: string) => void;
  placeholder?: string;
  required?: boolean;
  minLength?: number;
  disabled?: boolean;
  allowGenerate?: boolean;
  generateLength?: number;
  onCopied?: () => void;
}) {
  const [visible, setVisible] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!visible) return;
    const timer = window.setTimeout(() => setVisible(false), 15_000);
    return () => window.clearTimeout(timer);
  }, [visible]);

  async function handleCopy() {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      onCopied?.();
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      // Abaikan bila izin clipboard ditolak
    }
  }

  function handleGenerate() {
    if (disabled) return;
    const next = generateStrongPassword(generateLength);
    onChange(next);
    setVisible(true);
  }

  return (
    <div className="flex items-center gap-1.5">
      <div className="relative flex-1 min-w-0">
        <input
          type={visible ? "text" : "password"}
          autoComplete="new-password"
          required={required}
          minLength={minLength}
          disabled={disabled}
          placeholder={placeholder}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className={`w-full h-11 pl-3 pr-20 rounded-lg border text-sm disabled:opacity-50 ${visible ? "font-mono" : ""}`}
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        />
        <div className="absolute right-1.5 top-1/2 -translate-y-1/2 flex items-center gap-0.5">
          <button
            type="button"
            disabled={disabled}
            onClick={() => setVisible((v) => !v)}
            aria-label={visible ? "Sembunyikan password" : "Tampilkan password"}
            title={visible ? "Sembunyikan" : "Tampilkan"}
            className="w-8 h-8 rounded-md flex items-center justify-center hover:opacity-80 cursor-pointer disabled:opacity-40"
            style={{ color: "var(--text-secondary)" }}
          >
            {visible ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
          </button>
          <button
            type="button"
            disabled={disabled || !value}
            onClick={() => void handleCopy()}
            aria-label="Salin password"
            title="Salin"
            className="w-8 h-8 rounded-md flex items-center justify-center hover:opacity-80 cursor-pointer disabled:opacity-40"
            style={{ color: copied ? "var(--accent-primary)" : "var(--text-secondary)" }}
          >
            {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
          </button>
        </div>
      </div>

      {allowGenerate && (
        <button
          type="button"
          disabled={disabled}
          onClick={handleGenerate}
          aria-label="Generate password kuat"
          title="Generate password kuat (16 karakter)"
          className="h-11 px-3 rounded-lg border inline-flex items-center gap-1.5 text-xs font-medium shrink-0 hover:opacity-80 cursor-pointer disabled:opacity-40"
          style={{
            background: "var(--bg-canvas)",
            borderColor: "var(--border-strong)",
            color: "var(--text-primary)",
          }}
        >
          <Wand2 className="w-3.5 h-3.5" style={{ color: "var(--accent-primary)" }} />
          <span className="hidden sm:inline">Generate</span>
        </button>
      )}
    </div>
  );
}
