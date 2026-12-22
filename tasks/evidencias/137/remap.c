// AET-137: CPU of copying one 1080x2400 frame (stride 1088) between shared buffers, mapping both again or keeping them.
// cc -O2 remap.c -o /tmp/remap && /tmp/remap
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
static double ms(void){return clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID)/1e6;}
static int cmp(const void*a,const void*b){double x=*(double*)a,y=*(double*)b;return x<y?-1:x>y;}
int main(void){size_t n=1088*2400*4;n=(n+16383)&~16383UL;int fd[3];char*m[3];
 for(int i=0;i<3;i++){char s[32];snprintf(s,32,"/ae%d-%d",getpid(),i);fd[i]=shm_open(s,O_RDWR|O_CREAT,0600);shm_unlink(s);ftruncate(fd[i],n);m[i]=mmap(0,n,3,MAP_SHARED,fd[i],0);memset(m[i],i+1,n);}
 for(int keep=0;keep<2;keep++){double t[300];for(int f=0;f<300;f++){int d=f%3,s=(f+2)%3;double a=ms();
  char*D=keep?m[d]:mmap(0,n,3,MAP_SHARED,fd[d],0),*R=keep?m[s]:mmap(0,n,1,MAP_SHARED,fd[s],0);memcpy(D,R,n);if(!keep){munmap(D,n);munmap(R,n);}t[f]=ms()-a;usleep(4000);}
  qsort(t,300,8,cmp);printf("%s median %.2f p95 %.2f ms CPU per frame\n",keep?"kept":"mapped again",t[150],t[285]);}}
