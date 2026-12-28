= NOTES

Just notes and draft

== Simple bookmarklet

```js
javascript:(()=>{const t=prompt('Pixel name (without .png):');if(!t)return;const boxes=document.querySelectorAll('div[role="textbox"][contenteditable="true"]');const box=boxes[boxes.length-1];if(!box){alert('Open a Gmail compose window first');return;}const img=document.createElement('img');img.src='https://$PLACEHOLDER/img/'+encodeURIComponent(t)+'.png';img.width=5;img.height=3;img.alt='';img.style.cssText='display:flex;';const a=box.querySelector('.gmail_signature,.gmail_quote');if(a)a.parentNode.insertBefore(img,a);else box.appendChild(img);})();
```

== Sophisticated bookmarklet

```js
javascript:(()=>{const bs=[...document.querySelectorAll('div[role="textbox"][contenteditable="true"]')].filter(e=>e.offsetParent!==null);const b=bs.find(e=>e.contains(document.activeElement))||bs[bs.length-1];if(!b){alert('Open a Gmail compose window first');return;}const sc=b.closest('form,.M9,.AD')||document;const sEl=sc.querySelector('input[name="subjectbox"]')||document.querySelector('h2.hP');const slug=(sEl?(sEl.value||sEl.textContent||''):'').toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-|-$/g,'').slice(0,32);const d=new Date(),p=n=>String(n).padStart(2,'0');const def=d.getFullYear()+p(d.getMonth()+1)+p(d.getDate())+'-'+p(d.getHours())+p(d.getMinutes())+(slug?'-'+slug:'');const raw=prompt('Pixel name (without .png):',def);if(!raw)return;const name=raw.trim().replace(/\.png$/i,'').replace(/\s+/g,'-');if(!name)return;b.querySelectorAll('img[data-et="1"]').forEach(e=>e.remove());const img=document.createElement('img');img.dataset.et='1';img.src='https://$PLACEHOLDER/img/'+encodeURIComponent(name)+'.png';img.width=5;img.height=3;img.alt='';img.style.cssText='display:flex;border:0;margin:0;padding:0;pointer-events:none;';const a=b.querySelector('.gmail_signature,.gmail_quote');if(a)a.parentNode.insertBefore(img,a);else b.appendChild(img);b.dispatchEvent(new InputEvent('input',{bubbles:true}));b.style.outline='2px solid #34d399';setTimeout(()=>{b.style.outline='';},700);})();
```

== Raw HTML snippet

```html
<img
  src="https://$PLACEHOLDER/img/2026-12-id.png"
  width="5"
  height="3"
  alt=""
  style="display:flex;border:0;"
/>
```
