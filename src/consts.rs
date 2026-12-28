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
