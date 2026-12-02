// AkaPaws frontend. Plain ES module, no framework.
//
// The pet choice is sent as an `X-Pet: cat|dog` request header (via hls.js
// `xhrSetup`). The gateway forwards it to the ad service, which stitches a
// matching ad into the stream.

const VIDEOS = [
  {
    title: "Golden hour on the Cape coast",
    description: "Waves break over the rocks while the last light hits the mountains.",
    thumbnail: "/thumbnails/thumbnail-one.jpg",
    manifest: "/videos/video-one.m3u8",
    duration: 42,
  },
  {
    title: "First runs under the chairlift",
    description: "Snowboarders carve down a busy slope as the lifts keep turning.",
    thumbnail: "/thumbnails/thumbnail-two.jpg",
    manifest: "/videos/video-two.m3u8",
    duration: 60,
  },
  {
    title: "Hometrail Run",
    description: "POV Hometrail run with my new bike",
    thumbnail: "/thumbnails/mtb.jpg",
    manifest: "/videos/mtb.m3u8",
    duration: 60,
  },
  {
    title: "Busy Streets",
    description: "See how crowded our streets really are.",
    thumbnail: "/thumbnails/vespa.jpg",
    manifest: "/videos/vespa.m3u8",
    duration: 28,
  },
  {
    title: "City Traffic - Drone Capture",
    description: "Awesome drone footage captured yesterday evening with perfect lighting conditions",
    thumbnail: "/thumbnails/citytraffic.jpg",
    manifest: "/videos/citytraffic.m3u8",
    duration: 41,
  },

];

const PETS = { cat: "Cat", dog: "Dog" };
const STORAGE_KEY = "akapaws:pet";

const grid = document.querySelector(".video-grid");
const cardTemplate = document.querySelector("#video-card");
const toggle = document.querySelector(".pet-toggle");
const dialog = document.querySelector(".player");
const video = document.querySelector(".player-video");
const playerTitle = document.querySelector(".player-title");
const adBadge = document.querySelector(".ad-badge");

let pet = PETS[localStorage.getItem(STORAGE_KEY)] ? localStorage.getItem(STORAGE_KEY) : "cat";
let current = null; // the video playing in the dialog
let hls = null;

// ---------- Pet switch ----------

function renderPet() {
  toggle.dataset.pet = pet;
  toggle.setAttribute("aria-checked", String(pet === "dog"));
  toggle.setAttribute("aria-label", `Ads with ${pet === "cat" ? "cats" : "dogs"}. Switch to ${pet === "cat" ? "dogs" : "cats"}.`);
}

toggle.addEventListener("click", () => {
  pet = pet === "cat" ? "dog" : "cat";
  localStorage.setItem(STORAGE_KEY, pet);
  renderPet();
  // Reload what's playing so the new ad shows up right away.
  if (current) play(current);
});

// ---------- Cards ----------

function formatDuration(seconds) {
  const m = Math.floor(seconds / 60);
  const s = String(Math.round(seconds % 60)).padStart(2, "0");
  return `${m}:${s}`;
}

function renderCards() {
  const cards = VIDEOS.map((v) => {
    const node = cardTemplate.content.cloneNode(true);
    node.querySelector("img").src = v.thumbnail;
    node.querySelector(".card-duration").textContent = formatDuration(v.duration);
    node.querySelector(".card-title").textContent = v.title;
    node.querySelector(".card-desc").textContent = v.description;
    node.querySelector(".card-hit").addEventListener("click", () => open(v));
    return node;
  });
  grid.replaceChildren(...cards);
}

// ---------- Player ----------

function setAdPlaying(isAd) {
  adBadge.hidden = !isAd;
  adBadge.textContent = `${PETS[pet]} ad`;
}

function stop() {
  hls?.destroy();
  hls = null;
  video.removeAttribute("src");
  video.load();
  setAdPlaying(false);
}

function play(v) {
  stop();
  const src = v.manifest;

  if (window.Hls?.isSupported()) {
    hls = new Hls({
      xhrSetup: (xhr) => xhr.setRequestHeader("X-Pet", pet),
    });
    hls.on(Hls.Events.FRAG_CHANGED, (_, { frag }) => {
      setAdPlaying(new URL(frag.url, location.href).pathname.startsWith("/ad/"));
    });
    hls.loadSource(src);

    hls.attachMedia(video);
  } else if (video.canPlayType("application/vnd.apple.mpegurl")) {
    // Native HLS (older iOS Safari). It can't send custom headers, so the
    // gateway's default pet is used. No segment events either, so no ad badge.
    video.src = src;
  } else {
    playerTitle.textContent = "This browser can't play HLS video.";
    return;
  }
  video.play().catch(() => {
    // Autoplay can be blocked; the controls are there to start it manually.
  });
}

function open(v) {
  current = v;
  playerTitle.textContent = v.title;
  dialog.showModal();
  play(v);
}

dialog.addEventListener("close", () => {
  current = null;
  stop();
});
document.querySelector(".player-close").addEventListener("click", () => dialog.close());
dialog.addEventListener("click", (e) => {
  if (e.target === dialog) dialog.close(); // click on the backdrop
});

// hls.min.js is a deferred classic script; modules run after it, so Hls is ready.
renderPet();
renderCards();
