+++
title = "Merging NielsGouman.nl"
date = "2026-12-12"
description = "For years I had two personal websites: NielsGouman.nl in Dutch, and Nizzlay.com in English. Now there's one, with all 49 old posts moved over."

[taxonomies]
tags = ["IndieWeb"]

[extra]
social_media_card = "img/social_cards/blog_merging-nielsgouman-nl-into-nizzlay.png"
+++

The end of an era. For years, I've had two personal websites. NielsGouman.nl, in Dutch, and Nizzlay.com, in English. Now there's just one: everything from NielsGouman.nl has moved here.

<!-- toc -->

## NielsGouman.nl

I bought the domain in 2009, while I was still in school. I just wanted a personal website, a portfolio kind of thing. No grand strategy behind it, just something to play around with. It started out on WordPress, hosted on a friend's server, and it has gone through many iterations since, on many different stacks of software and hosting. Most recently, Hugo.

The site became more active when I started my business, which initially didn't even have a name. Obviously I had no idea what I was doing on the business side, but I'd heard that blogging was a good way to do marketing. Coming from a technical background, and not knowing anything about marketing, I figured I'd just do that then: blog. So I wrote about lifehacking, meetups, talks and productivity tools.

Later, when I'd learned a bit more about business, and the business got renamed to Strategisch Lui, I moved most of that onto its own website, and NielsGouman.nl went mostly silent. But I kept coming back to it in different phases of my life, using it as my online playground. Even if the content didn't change much, the code and infrastructure did.

I started Nizzlay.com mostly to transition into writing more in English, which to me didn't make much sense on a `.nl` domain.

## Why merge?

Mostly for maintenance. I'd been neglecting NielsGouman.nl to the point that I couldn't even run it locally anymore, and I had no desire to deal with getting everything up to date. Especially compared to all the quality of life improvements I have in the stack for Nizzlay.com, such as [compressing images](@/blog/compressing-images-on-commit.md).

So why not just let the old site go offline? Because I didn't want to lose the history. And since I wanted Nizzlay.com to be a hybrid Dutch and English website anyway, I might as well move the posts from NielsGouman.nl over, and merge the two sites.

Some of those old posts are definitely cringe. But whatever: that's partially the time they were written in, and the person I was at the time. There's also some stuff I'm still quite impressed with. Either way, I don't want to make big updates to those posts. They're a part of history, which is why every post shows its date.

## Two languages, one blog

The Dutch posts are mixed into the English blog, instead of living in a separate Dutch section. One archive, one feed, one set of tags.

Each post does get the right language in its metadata (`lang="nl"`), so browsers and search engines know what they're dealing with. I didn't use Zola's multilingual setup, as that's meant for translations of the same content, and it switches the whole interface to the other language.

I suspect I'll mainly write in English here. I like what [Ton Zijlstra](https://www.zylstra.org/) is doing, mixing both. Some topics just *feel* more Dutch, maybe because they're related to the Netherlands, and only make sense to Dutch people. Most of the time, though, it doesn't matter much, and I'll default to English.

I'm bilingual. I'm a native Dutch speaker, and perfectly fluent in English. I work in English, and even mostly speak English at home with my partner. But I'm still Dutch, and I live in the Netherlands. In a conversation, I can switch languages in the middle of a sentence (like my son, who's being raised trilingual, sometimes does), and I might not even notice.

## What changed in the move

- **49 posts**, from 2009 to 2022, converted from Hugo to Zola, with their images and downloads.
- **Tags:** similar tags merged, and all of them translated to English.
- **YouTube and Vimeo:** I had to create components for the embeds. They're privacy-friendly now, using youtube-nocookie.com, and Vimeo's "do not track".
- **Old URLs keep working:** every post has aliases for its old URLs, so they redirect to the new ones.

Nothing has been edited, and nothing was left out. Given the long history of NielsGouman.nl, some posts have been lost or deleted over the years, but whatever was online before the migration is still online now, here.

## The pages

The pages of NielsGouman.nl already had English versions here: Over Niels, Nu, Wensenlijstje, Tools and Contact became [About](@/pages/about.md), [Now](@/pages/now.md), [Wishlist](@/pages/wishlist.md), [Uses](@/pages/uses.md) and [Hello](@/pages/hello.md). Their old URLs redirect to the new pages.

There's nothing specific from the old pages that I want to bring back. But I do believe there might be more content I could dig up and give a new home. I've been blogging on many different websites over the years, not all of them are still online. No promises.

## What happens to NielsGouman.nl?

I've set up redirects to this site, and I'll keep paying for the domain for the rest of my life. It's still my name, and I want to own that domain forever.

For now, I've decided to keep it simple, and publish everything on Nizzlay.com. But who knows, I might change my mind in the future.
