import { FASTElement, customElement, html } from "@microsoft/fast-element";

@customElement({ name: "fast-greeting", template: html`<p>hello</p>` })
export class FastGreeting extends FASTElement {}
