// 1x1 transparent PNG
pub(crate) const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x04, 0x00, 0x00, 0x00, 0xB5, 0x1C, 0x0C,
    0x02, 0x00, 0x00, 0x00, 0x0B, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64, 0x60, 0x00, 0x00,
    0x00, 0x06, 0x00, 0x02, 0x30, 0x81, 0xD0, 0x2F, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

pub(crate) const CARD_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>Merry Christmas!</title>
  <style>
    body { margin:0; min-height:100vh; display:grid; place-items:center;
           background:linear-gradient(135deg,#132a13,#1b4332,#2d6a4f);
           color:#fff; font-family:system-ui,sans-serif; text-align:center; }
    .card { padding:48px 36px; border-radius:20px; background:rgba(255,255,255,0.1);
            box-shadow:0 12px 40px rgba(0,0,0,0.35); max-width:420px; margin:16px; }
    h1 { font-size:2.2rem; margin:0 0 12px; }
    p { font-size:1.1rem; opacity:0.9; margin:0; }
  </style>
</head>
<body>
  <div class="card">
    <div style="font-size:3rem;margin-bottom:12px;">🎄✨</div>
    <h1>Merry Christmas!</h1>
    <p>Wishing you warmth, joy, and a happy holiday season.</p>
  </div>
</body>
</html>"#;
