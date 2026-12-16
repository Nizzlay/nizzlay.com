// Swaps a click-to-load video (templates/components/video.html) for the
// YouTube or Vimeo player when it's clicked. Clicks with a modifier key, or
// with the middle button, follow the link to the video instead. A module, so
// it runs once however many videos a page has.
document.addEventListener('click', (event) => {
    const link = event.target.closest('a.video[data-embed]');
    if (!link || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
        return;
    }
    event.preventDefault();
    const player = document.createElement('iframe');
    player.src = link.dataset.embed;
    player.title = link.dataset.title;
    player.allow = link.dataset.allow;
    player.allowFullscreen = true;
    player.referrerPolicy = 'strict-origin-when-cross-origin';
    link.replaceWith(player);
    player.focus();
});
