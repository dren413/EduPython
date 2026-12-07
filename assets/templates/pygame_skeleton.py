import pygame, sys
from pygame.locals import *

pygame.init()
SIZE = (400, 300) # width and height of the pygame screen
screen = pygame.display.set_mode(SIZE)
pygame.display.set_caption("Hello world!")
screen.fill("white") # colour arguments can be names (str)
FPS = 30 # frames per second
clock = pygame.time.Clock()

done = False
while not done:
    for event in pygame.event.get():
        if event.type == QUIT:
            done = True
        # elif event.type == # check for user interaction
        # do some cool stuff!
    pygame.display.update() # visible only after the next event.get() !
    clock.tick(FPS)
pygame.quit()
sys.exit()
