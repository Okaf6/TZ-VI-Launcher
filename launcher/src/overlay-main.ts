import "@fontsource/barlow-condensed/latin-700.css";
import { mount } from "svelte";
import Overlay from "./pages/Overlay.svelte";

const target = document.getElementById("app");
if (!target) throw new Error("#app is missing from overlay.html");

mount(Overlay, { target });
