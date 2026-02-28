# Comma

A just intonation digital keyboard

## todo
- mutiple notes/harmonic
    - show lcd/mcd of frequencies/ratios being played
    - well, gcd makes more sense? greatest common divisor
    - have distinct color for each note played, based on hand
    - ie follow green color scheme for left, blue for right, etc
    - then show/highlight any ratios that match up between the played frequencies from the available ratios that are normally being used in the display (like the ones being pulled from the keys)
- keyboard 12edo display should show full 184 keys of piano
    - or have a toggle that shows full board vs 1 octave vs 2 octave vs range from set keys
- determine number of keys
- what are the essential ratios to have?
    - what ratios make the most sense harmonically
    - what ratios get us the closes to the current 12edo
- consider also using the golden ratio as an interval lol
    - both positive and negative
- default ratios
    - presets with a variety of preset ratios
    - toggle between defaults
- ability to save named ratio presets
- convert to plugin for ableton?
    - how do plugins function with direct frequencies
- make repo readable and move to github
- hardware
    - cheapest pcb or self contained device
    - types of pressure sensitive keys to use
    - onboard sound?
- ratios don't exactly line up when in linear mode with the keyboard

## Tech Stack
- Rust with Cpal and Egui
- eframe

## UI and Layout
- Bosanquet-Wilson
- "time/hertz line" to show the relative distance within 2:1 and 1:2 ratios

## Issues to think about
- How do chords work?
    - based off the first note played of a chord
        - meaning the first note played is the new fundamental and subsequent notes are based on the one held
    - based off of the last note played
        - thinking of each chord as a clean slate, so you are relatively centered for every chord based on the last
        - eg. cmaj (c e g) is last played, where c was the fundamental (523), after release, the center/fundamental key is based on c (523)

- how do you reset?
    - ie play a sequence, but want to reset to a set "root" or fundamental
    - not an issue if you design the piece so that you have a ratio that eventually goes back to your desired root
        - maybe the key feature of this system, have to design to get back to the fundamental frequency
    - have hotkeys/dedicated keys for set frequencies for a piece?

- What would the "board" layout even be
    - split/2 hand/2 sections
        - since each note would be relative to the last played, would not need more than the largest interval played up or down for each hand section
        - 2 "hand" sections, a left and a right hand, each has a range of 1:10 to 10:11 (or whatever ratios we set)
        - is each hand independently tracking frequencies?
            - way harder to keep track of but more control
        - how would it work if they were not separate?
            - still last note played would set as root?
            - then the opposite hand would just be 1 octave higher/lower
        - so if we went octave to octave in both hands with 1:2 through 1:10
            - 9 below + fundamental + 9 above per hand
            - 38 total, 19 per hand
            
- What intervals
    - research commonly used intervals and their intervals
    - if we go isomorphic
        - could have a center key as the fundamental with the more common intervals around the center
        - then more abstract ratios further away
        - if we continue with the 2 sections/hands approach, then it would make sense to have 2 sections with the intervals above to the right and below to the left of the "circles"

## Links/Research
- https://www.reddit.com/r/microtonal/comments/1plb6bo/a_microtonal_hexgrid_visualizer_for_exploring/
- https://en.wikipedia.org/wiki/Harmonic_series_(music)
- https://en.wikipedia.org/wiki/Generalized_keyboard
- similar idea https://www.reddit.com/r/classicalmusic/comments/15wk2ah/a_just_intonation_keyboard_with_shifting_tonality/
- https://archive.bridgesmathart.org/2018/bridges2018-403.pdf
- https://en.wikipedia.org/wiki/Just_intonation
- https://music.stackexchange.com/questions/7986/why-is-just-intonation-impractical
- https://en.wikipedia.org/wiki/Pythagorean_tuning


# General System Design Notes
- why do we need to define and remain in a key signature?
- why is our scale defined off of our key and not of our recent/relevant notes?