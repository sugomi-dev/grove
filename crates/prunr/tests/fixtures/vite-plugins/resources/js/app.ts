import { createApp } from "vue";
import routes from "~pages";
import { setupLayouts } from "virtual:generated-layouts";
import HomeIcon from "~icons/mdi/home";

createApp({ components: { HomeIcon } }).mount(setupLayouts(routes));
