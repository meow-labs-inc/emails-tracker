export const fetchJsonImpl = (method) => (url) => (bodyStr) => () => {
  const init = {
    method,
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
  };
  if (bodyStr !== null) {
    init.body = bodyStr;
  }
  return fetch(url, init).then(async (resp) => {
    const text = await resp.text();
    let data = {};
    try {
      data = text ? JSON.parse(text) : {};
    } catch (_) {
      data = {};
    }
    if (!resp.ok) {
      throw new Error(data.error || `HTTP ${resp.status}`);
    }
    return data;
  });
};
