const root = document.documentElement;
let queued = 0;
function scrolled() {
  queued = 0;
  const room = root.scrollHeight - innerHeight;
  root.style.setProperty("--read", room > 0 ? Math.min(1, scrollY / room).toFixed(4) : "0");
  document.body.classList.toggle("scrolled", scrollY > 24);
}
for (const kind of ["scroll", "resize"]) addEventListener(kind, () => (queued ||= requestAnimationFrame(scrolled)), { passive: true });
scrolled();

const menu = document.querySelector(".menu");
if (menu) {
  addEventListener("click", (event) => {
    if (menu.open && (!menu.contains(event.target) || event.target.closest("a"))) menu.open = false;
  });
  addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !menu.open) return;
    menu.open = false;
    menu.querySelector("summary").focus();
  });
}
