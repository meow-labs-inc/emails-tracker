= NOTES

Just notes and draft

```js
javascript:(()=>{const t=prompt('Pixel name (without .png):');if(!t)return;const boxes=document.querySelectorAll('div[role="textbox"][contenteditable="true"]');const box=boxes[boxes.length-1];if(!box){alert('Open a Gmail compose window first');return;}const img=document.createElement('img');img.src='https://$PLACEHOLDER/img/'+encodeURIComponent(t)+'.png';img.width=1;img.height=1;img.alt='';img.style.cssText='display:block;opacity:0;';box.appendChild(img);})();
```


```js
javascript:(()=>{const bs=[...document.querySelectorAll('div[role="textbox"][contenteditable="true"]')].filter(e=>e.offsetParent!==null);const b=bs.find(e=>e.contains(document.activeElement))||bs[bs.length-1];if(!b){alert('Open a Gmail compose window first');return;}const sc=b.closest('form,.M9,.AD')||document;const sEl=sc.querySelector('input[name="subjectbox"]')||document.querySelector('h2.hP');const slug=(sEl?(sEl.value||sEl.textContent||''):'').toLowerCase().replace(/[^a-z0-9]+/g,'-').replace(/^-|-$/g,'').slice(0,32);const d=new Date(),p=n=>String(n).padStart(2,'0');const def=d.getFullYear()+p(d.getMonth()+1)+p(d.getDate())+'-'+p(d.getHours())+p(d.getMinutes())+(slug?'-'+slug:'');const raw=prompt('Pixel name (without .png):',def);if(!raw)return;const name=raw.trim().replace(/\.png$/i,'').replace(/\s+/g,'-');if(!name)return;b.querySelectorAll('img[data-et="1"]').forEach(e=>e.remove());const img=document.createElement('img');img.dataset.et='1';img.src='https://$PLACEHOLDER/img/'+encodeURIComponent(name)+'.png';img.width=1;img.height=1;img.alt='';img.style.cssText='width:1px;height:1px;max-width:1px;max-height:1px;border:0;margin:0;padding:0;display:inline-block;opacity:0;pointer-events:none;';const q=b.querySelector('.gmail_quote');if(q&&q.parentNode===b)b.insertBefore(img,q);else b.appendChild(img);b.dispatchEvent(new InputEvent('input',{bubbles:true}));b.style.outline='2px solid #34d399';setTimeout(()=>{b.style.outline='';},700);})();
```

```html
<img
  src="https://$PLACEHOLDER/img/2026-12-id.png"
  width="1"
  height="1"
  alt=""
  border="0"
  style="width:1px;height:1px;max-width:1px;max-height:1px;border:0;outline:none;text-decoration:none;"
/>
```
