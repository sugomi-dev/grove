import { Component, h } from "@stencil/core";
import { label } from "./label";

@Component({ tag: "my-button", styleUrl: "my-button.scss", shadow: true })
export class MyButton {
  render() {
    return <button>{label}</button>;
  }
}
