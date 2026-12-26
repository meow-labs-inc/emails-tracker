let pdfjsLibCache = null;

async function loadPdfJs() {
  if (pdfjsLibCache) return pdfjsLibCache;
  const cdns = [
    {
      lib: "https://cdn.jsdelivr.net/npm/pdfjs-dist@4.4.168/build/pdf.min.mjs",
      worker: "https://cdn.jsdelivr.net/npm/pdfjs-dist@4.4.168/build/pdf.worker.min.mjs",
    },
    {
      lib: "https://cdnjs.cloudflare.com/ajax/libs/pdf.js/4.4.168/pdf.min.mjs",
      worker: "https://cdnjs.cloudflare.com/ajax/libs/pdf.js/4.4.168/pdf.worker.min.mjs",
    },
  ];
  let lastErr = null;
  for (const cdn of cdns) {
    try {
      const mod = await import(/* @vite-ignore */ cdn.lib);
      mod.GlobalWorkerOptions.workerSrc = cdn.worker;
      pdfjsLibCache = mod;
      return mod;
    } catch (err) {
      lastErr = err;
    }
  }
  throw new Error("Failed to load PDF.js from CDN: " + (lastErr?.message || "network error"));
}

async function extractTextFromPdf(file) {
  const pdfjs = await loadPdfJs();
  const buf = await file.arrayBuffer();
  const pdf = await pdfjs.getDocument({ data: new Uint8Array(buf) }).promise;
  const allLines = [];

  for (let pageNum = 1; pageNum <= pdf.numPages; pageNum++) {
    const page = await pdf.getPage(pageNum);
    const content = await page.getTextContent();
    const rows = [];
    for (const item of content.items) {
      if (!("str" in item) || !item.str.trim()) continue;
      const x = item.transform[4];
      const y = item.transform[5];
      let row = rows.find((r) => Math.abs(r.y - y) < 3.5);
      if (!row) {
        row = { y, parts: [] };
        rows.push(row);
      }
      row.parts.push({ x, str: item.str });
    }
    rows.sort((a, b) => b.y - a.y);
    for (const row of rows) {
      row.parts.sort((a, b) => a.x - b.x);
      const line = row.parts.map((p) => p.str).join(" ").replace(/\s+/g, " ").trim();
      if (line) allLines.push(line);
    }
  }
  return allLines.join("\n");
}

export const extractFileTextImpl = (file) => () => {
  const name = (file.name || "").toLowerCase();
  if (name.endsWith(".pdf") || file.type === "application/pdf") {
    return extractTextFromPdf(file);
  }
  return file.text();
};

function getTzOffsetMs(utcMs, timeZone) {
  const dtf = new Intl.DateTimeFormat("en-US", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  });
  const parts = {};
  for (const p of dtf.formatToParts(new Date(utcMs))) {
    parts[p.type] = p.value;
  }
  const asUtc = Date.UTC(
    Number(parts.year),
    Number(parts.month) - 1,
    Number(parts.day),
    Number(parts.hour) % 24,
    Number(parts.minute),
    Number(parts.second)
  );
  return asUtc - utcMs;
}

export const zonedToUtcMs = (year) => (month) => (day) => (hour) => (minute) => (second) => (timeZone) => {
  const target = Date.UTC(year, month - 1, day, hour, minute, second);
  const tz = (timeZone || "").trim();
  if (!tz || tz.toUpperCase() === "UTC" || tz.toUpperCase() === "GMT") {
    return target;
  }
  try {
    let guess = target - getTzOffsetMs(target, tz);
    guess = target - getTzOffsetMs(guess, tz);
    return guess;
  } catch (_) {
    return target;
  }
};

export const isoFromUtcMs = (ms) => new Date(ms).toISOString();

export const parseDateMsImpl = (str) => {
  const d = new Date(str);
  return Number.isNaN(d.getTime()) ? null : d.getTime();
};

export const formatLocalTime = (iso) => {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
};

export const encodeURIComponentImpl = (s) => encodeURIComponent(s);

export const confirmDialog = (msg) => () => window.confirm(msg);

export const clickElementById = (id) => () => {
  const el = document.getElementById(id);
  if (el) el.click();
};

export const getDraggedFiles = (ev) => () => {
  const dt = ev.dataTransfer;
  if (!dt || !dt.files) return [];
  return Array.from(dt.files);
};

export const getInputFiles = (ev) => () => {
  const target = ev.target;
  if (!target || !target.files) return [];
  return Array.from(target.files);
};

export const resetInputValueById = (id) => () => {
  const el = document.getElementById(id);
  if (el) el.value = "";
};
