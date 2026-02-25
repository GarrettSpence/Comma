# Comma

A just intonation digital keyboard

## todo
- update how holding a note(s) is calculated
- display shows our assigned ratios
- keyboard thing for testing, map keys to keyboard
- wave form display
- display 12tet relative notes on the grid
- mutiple notes/harmonic
    - show lcd/mcd of frequencies/ratios being played
- determine number of keys
- what are the essential ratios to have?
    - what ratios make the most sense harmonically
    - what ratios get us the closes to the current 12edo

## Tech Stack
- Rust with Cpal and Egui
- eframe

## UI and Layout
- Bosanquet-Wilson
- "time/hertz line" to show the relative distance within 2:1 and 1:2 ratios

# Todo
- show ratios for 1:2 through 1:10, and the inverse
- consider also using the golden ratio as an interval lol
    - both positive and negative
- create second keyboard mode that is just keys for the intervals, relative to the fundamental frequency
    - ie, play an a (440), keys above and below are the ratios based off of 440
    - then, have the next note played become the fundamental frequency, and have all of the notes above and below recalculate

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
