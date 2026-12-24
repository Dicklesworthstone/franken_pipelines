/** The page's behaviour: figures that load as they come near, entrances, and the chapter marker. */
type Start = (fig: HTMLElement) => void | Promise<void>;
const proof = () => import("../figures/proof");
const evidence = () => import("../figures/evidence");
const rates = () => import("../figures/rates");
const liquids = () => import("../figures/liquids");
const gasday = () => import("../figures/gasday");
const agents = () => import("../figures/agents");
const project = () => import("../figures/status");
const figures: Record<string, () => Promise<Start>> = {
  review: async () => (await proof()).review,
  filing: async () => (await proof()).filing,
  accounts: async () => (await proof()).accounts,
  claims: async () => (await evidence()).claims,
  refusals: async () => (await evidence()).refusals,
  indexes: async () => (await rates()).indexes,
  invoices: async () => (await rates()).invoices,
  refund: async () => (await rates()).refund,
  apportion: async () => (await liquids()).apportion,
  batches: async () => (await liquids()).batches,
  quality: async () => (await liquids()).quality,
  clock: async () => (await gasday()).clock,
  allocate: async () => (await gasday()).allocate,
  outage: async () => (await import("../figures/outage")).outage,
  correction: async () => (await import("../figures/books")).correction,
  envelope: async () => (await agents()).envelope,
  release: async () => (await agents()).release,
  terminal: async () => (await import("../figures/terminal")).terminal,
  desk: async () => (await import("../figures/gym")).desk,
  seal: async () => (await import("../figures/seal")).seal,
  crates: async () => (await project()).crates,
  jobs: async () => (await import("../figures/company")).company,
};

// A chapter's own address (/rates/ and so on) is the whole page, opened at that chapter. Figures
// above it grow as they mount, so the chapter is held in place until the reader takes over.
const opening = document.body.dataset.start;
if (opening && !location.hash) {
  const target = document.getElementById(opening);
  if (target) {
    history.scrollRestoration = "manual";
    let held = true;
    const pin = () => held && target.scrollIntoView({ block: "start", behavior: "instant" });
    const grown = new ResizeObserver(pin);
    const release = () => {
      held = false;
      grown.disconnect();
    };
    for (const kind of ["wheel", "touchstart", "keydown", "pointerdown"]) addEventListener(kind, release, { once: true, passive: true });
    setTimeout(release, 5000);
    requestAnimationFrame(pin);
    grown.observe(document.querySelector("main")!);
  }
}

async function mount(el: HTMLElement) {
  const load = figures[el.dataset.fig!];
  if (!load) return;
  try {
    await (await load())(el);
    el.dataset.ready = "";
  } catch (error) {
    console.error(`Figure ${el.dataset.fig} did not start`, error);
    const note = document.createElement("p");
    note.className = "fallback";
    note.textContent = "This figure didn’t load. Reloading the page usually fixes it.";
    (el.querySelector(".fig-body") ?? el).append(note);
  }
}

function once(elements: Iterable<Element>, margin: string, then: (el: HTMLElement) => void) {
  const watch = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        watch.unobserve(e.target);
        then(e.target as HTMLElement);
      }
    },
    { rootMargin: margin },
  );
  for (const el of elements) watch.observe(el);
}
once(document.querySelectorAll("[data-fig]"), "900px 0px", (el) => void mount(el));
once(document.querySelectorAll(".reveal"), "0px 0px -6% 0px", (el) => el.classList.add("seen"));

const hero = document.querySelector<HTMLElement>("[data-hero]");
if (hero) void import("./hero").then((m) => m.hero(hero)).catch((error) => console.error("The line did not start", error));

// Marks the chapter being read in the header.
const spies = [...document.querySelectorAll<HTMLElement>("[data-spy]")];
const chapters = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
let current = "";
let queued = 0;
const spy = () => {
  queued = 0;
  const line = innerHeight * 0.4;
  const hit = chapters.find((c) => {
    const box = c.getBoundingClientRect();
    return box.top <= line && box.bottom > line;
  });
  const id = hit?.dataset.chapter ?? "";
  if (id === current) return;
  current = id;
  for (const a of spies) {
    if (a.dataset.spy === id) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
};
addEventListener("scroll", () => (queued ||= requestAnimationFrame(spy)), { passive: true });
spy();

const palette = document.querySelector<HTMLDialogElement>(".palette");
if (palette) void import("./search").then((m) => m.search(palette));

// Hands a chapter's address to the phone's share sheet, or copies it.
document.addEventListener("click", (event) => {
  const button = (event.target as Element).closest<HTMLElement>("[data-share]");
  if (!button) return;
  const url = new URL(button.dataset.share!, location.origin).href;
  const label = button.querySelector("span")!;
  const say = (text: string) => {
    label.textContent = text;
    setTimeout(() => (label.textContent = "Share this chapter"), 2200);
  };
  if (navigator.share && matchMedia("(pointer: coarse)").matches) void navigator.share({ title: button.dataset.title, url }).catch(() => {});
  else
    void navigator.clipboard.writeText(url).then(
      () => say("Link copied"),
      () => say(url),
    );
});
