/**
 * Redraws an element by changing only what differs. The picked line's panel is redrawn with every step of the solver, and a
 * button swapped between a press and its release loses the click, and the keyboard its place.
 */
export function patch(old: Element, html: string) {
  const next = document.createElement("template");
  next.innerHTML = html;
  children(old, next.content);
}

const text = (e: ParentNode & Node) => [...e.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && n.textContent!.trim());
/** Two elements are the same one, changed, when they have the same tag and do the same thing. */
const same = (a: Element, b: Element) => a.tagName === b.tagName && a.getAttribute("data-do") === b.getAttribute("data-do");

function children(old: Element, next: ParentNode & Node) {
  const a = [...old.children], b = [...next.children];
  if (a.length !== b.length || text(old) || text(next) || !a.every((e, i) => same(e, b[i]!))) return old.replaceChildren(...next.childNodes);
  a.forEach((e, i) => {
    const to = b[i]!;
    if (e.isEqualNode(to)) return;
    for (const { name } of [...e.attributes]) if (!to.hasAttribute(name)) e.removeAttribute(name);
    for (const { name, value } of to.attributes) if (e.getAttribute(name) !== value) e.setAttribute(name, value);
    children(e, to);
  });
}
