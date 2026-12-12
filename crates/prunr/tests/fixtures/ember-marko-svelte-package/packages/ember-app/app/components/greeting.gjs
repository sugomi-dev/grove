import Component from "@glimmer/component";
import { format } from "ember-app/utils/format";

export default class Greeting extends Component {
  get text() {
    return format(this.args.name);
  }

  <template>
    <p>{{this.text}}</p>
  </template>
}
