+++
title = "POSSE"
date = "2025-01-23"
updated = "2026-12-21T15:54"
aliases = ["/blog/changes-2025-01-23/"]
description = "The IndieWeb says you should POSSE, so I've set things up for that: new posts go to Mastodon and Twitter, and search engines get a ping via IndexNow."

[taxonomies]
tags = ["Changelog", "IndieWeb"]

[extra]
social_media_card = "img/social_cards/blog_posse.png"
+++

The IndieWeb says you should *POSSE*.

> Publish (on your) Own Site, Syndicate Elsewhere.

So I've set some things up for that.

<!-- toc -->

## Mastodon

Initially I wanted to use [EchoFeed](https://echofeed.app/), but for some reason it couldn't fetch the RSS feed. 🤷‍♂️

So I decided to use [MastoRSSbot](https://github.com/marketplace/actions/mastofeedbot) as a GitHub action in the repository. 

Their example assumes you'd set it up as a cronjob, but that seemed a bit wasteful. It might be days, or weeks, before I post anything new. Since I can guarantee there won't be anything new as long as the deploy pipeline hasn't run, might as well trigger it on a merge to `main` instead, and make sure it depends on the fact that the updated site has been published.

```yml
{{< remote_text src="/.github/workflows/MastoRSSbot.yml" />}}
```

Initially it did post for each item in the RSS feed, which was a bit spammy, but I'm assuming that's because it had to build up a cache. I have since cleaned up those posts, so let's see how it goes from now on.

## Twitter (or X?)

Regardless of our opinions of Twitter[^1], it's still a place we can syndicate to, so that's what I've set up.

Here I used Zapier, which seems to have no issues with the feed. Set Zapier to check the RSS feed, and whenever anything new is there it will post it to Twitter (through Buffer). 

Had to go through Buffer, since Twitter is charging an obscene amount of money to use their API, which Zapier (understandably) decided not to want to pay.

![POSSE to Twitter (X) through Buffer, using Zapier](/zapier-buffer-twitter.png)

## IndexNow

Let's consider search engines also a place that can be syndicated towards. Sure they'll find the site by themselves eventually, but it's nice to let them know when changes have happened, so the crawling can be more efficient.

For previous websites I had a simple curl in the pipeline to ping, something like: 

```yml
- curl https://google.com/ping?sitemap=https://nizzlay.com/sitemap.xml
- curl https://www.bing.com/ping?sitemap=https://nizzlay.com/sitemap.xml
```

Which would basically tell them to check out this sitemap, as something has been updated. But it seems both Google and Bing have since deprecated and removed this method.

It seems that Bing, and some other search engines, have switched to [IndexNow](https://www.bing.com/indexnow/getstarted). For which I've also implemented another [GitHub action](https://github.com/marketplace/actions/indexnow-action). Again only triggering after I've actually deployed a new version of the site, no need for a cron.

This action takes the latest version of my sitemap, checks which pages have been updated in the last day, and sends that to IndexNow as an array of URL's.

As recommended in the `README`, I have dynamically added the key file website by adding it into the static folder before building using Zola, which will simply copy the file to be deployed.

{% raw %}
```yml
      - name: Setup IndexNow # Generate files dynamically to prevent them from being leaked in public repositories.
        run: echo ${{ secrets.INDEXNOW_KEY }} > static/${{ secrets.INDEXNOW_KEY }}.txt
```
{% endraw %}

And then implement the action:

```yml
{{< remote_text src="/.github/workflows/IndexNow.yml" />}}
```



[^1]: I opened it up today, for the first time in forever. The timeline was full of people I don't follow, creating a whole lot of drama about things I don't care about. Fine for syndicating towards, but you won't find me there for anything else.